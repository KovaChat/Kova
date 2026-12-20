use std::{path::PathBuf, sync::Arc};

use futures_util::{StreamExt, stream};
use matrix_sdk::{Client, ruma::OwnedRoomId};
use serde_json::{Value, json};
use tokio::sync::{Mutex, mpsc::UnboundedSender};

use crate::{
    Error, Event,
    emoji::{
        EmojiEvent, PackRef,
        batch::{self, Change},
        library,
        packs::PackLoader,
        send,
        shortcode::{slug, unique_shortcode},
    },
};

use super::{
    PackEdit,
    images::{ExistingImage, upload},
    pack::{parse_room, read, write},
    report::EditReport,
};

const UPLOAD_CONCURRENCY: usize = 4;
const DEFAULT_PACK_KEY: &str = "";
const MISSING: &str = "no longer in the pack";

#[derive(Clone)]
pub(crate) struct Writer {
    pub client: Client,
    pub loader: PackLoader,
    pub events: UnboundedSender<Event>,
    pub lock: Arc<Mutex<()>>,
}

impl Writer {
    pub async fn edit(&self, pack: PackRef, edits: Vec<PackEdit>) {
        let mut report = EditReport::new(pack.clone());
        let result = self.run_edit(&pack, edits, &mut report).await;
        self.finish(report, result, &[&pack]);
    }

    pub async fn transfer(
        &self,
        from: PackRef,
        to: PackRef,
        shortcodes: Vec<Arc<str>>,
        keep: bool,
    ) {
        let mut report = EditReport::new(to.clone());
        let result = self
            .run_transfer(&from, &to, shortcodes, keep, &mut report)
            .await;
        self.finish(report, result, &[&from, &to]);
    }

    pub async fn create(
        &self,
        room_id: Arc<str>,
        name: String,
        image: Option<(String, ExistingImage)>,
    ) {
        let mut pack = PackRef::Room {
            room_id: room_id.clone(),
            state_key: DEFAULT_PACK_KEY.into(),
        };
        let result = self
            .run_create(&room_id, &name, image.as_ref(), &mut pack)
            .await;
        let mut report = EditReport::new(pack.clone());
        report
            .added
            .extend(image.map(|(shortcode, _)| shortcode.into()));
        self.finish(report, result, &[&pack]);
    }

    async fn run_edit(
        &self,
        pack: &PackRef,
        edits: Vec<PackEdit>,
        report: &mut EditReport,
    ) -> Result<(), String> {
        let mut changes = Vec::new();
        for edit in edits {
            changes.extend(self.changes(edit, report).await?);
        }
        if changes.is_empty() {
            return Ok(());
        }
        let _guard = self.lock.lock().await;
        let mut content = read(&self.client, pack).await?;
        let applied = batch::apply(&mut content, changes)?;
        write(&self.client, pack, &content).await?;
        report.absorb(&applied);
        Ok(())
    }

    async fn changes(
        &self,
        edit: PackEdit,
        report: &mut EditReport,
    ) -> Result<Vec<Change>, String> {
        Ok(match edit {
            PackEdit::Rename(name) => vec![Change::Rename(name)],
            PackEdit::SetAvatar(path) => {
                let image = upload(&self.client, &path).await?;
                vec![Change::SetAvatar(
                    image["url"].as_str().unwrap_or_default().into(),
                )]
            }
            PackEdit::SetUsage(usage) => vec![Change::SetUsage(usage)],
            PackEdit::RenameEmoji { from, to } => vec![Change::RenameImage {
                from: from.to_string(),
                to,
            }],
            PackEdit::SetBody { shortcode, body } => vec![Change::SetBody {
                shortcode: shortcode.to_string(),
                body,
            }],
            PackEdit::ReplaceImage { shortcode, path } => vec![Change::SetImage {
                shortcode: shortcode.to_string(),
                image: upload(&self.client, &path).await?,
            }],
            PackEdit::Remove(shortcodes) => vec![Change::Remove(
                shortcodes.iter().map(|code| code.to_string()).collect(),
            )],
            PackEdit::Upload(files) => {
                let entries = self.upload_all(files, report).await;
                if entries.is_empty() {
                    Vec::new()
                } else {
                    vec![Change::Insert(entries)]
                }
            }
            PackEdit::AddExisting { shortcode, image } => {
                vec![Change::Insert(vec![(shortcode, image.entry())])]
            }
            PackEdit::Delete => vec![Change::Clear],
        })
    }

    async fn run_transfer(
        &self,
        from: &PackRef,
        to: &PackRef,
        shortcodes: Vec<Arc<str>>,
        keep: bool,
        report: &mut EditReport,
    ) -> Result<(), String> {
        if from == to {
            return Ok(());
        }
        let codes: Vec<String> = shortcodes.iter().map(|code| code.to_string()).collect();
        let _guard = self.lock.lock().await;
        let mut source = read(&self.client, from).await?;
        let entries = batch::image_entries(&source, &codes);
        let missing: Vec<String> = codes
            .iter()
            .filter(|code| !entries.iter().any(|(found, _)| found == *code))
            .cloned()
            .collect();
        report.fail(&missing, MISSING);
        if entries.is_empty() {
            return Ok(());
        }
        let mut target = read(&self.client, to).await?;
        let mut applied = batch::apply(&mut target, vec![Change::Insert(entries)])?;
        write(&self.client, to, &target).await?;
        if keep {
            report.absorb(&applied);
            return Ok(());
        }
        let mut moved = std::mem::take(&mut applied.skipped);
        report.absorb(&applied);
        moved.extend(applied.added.into_iter().map(|(requested, _)| requested));
        if moved.is_empty() {
            return Ok(());
        }
        batch::apply(&mut source, vec![Change::Remove(moved)])?;
        Ok(write(&self.client, from, &source).await?)
    }

    async fn run_create(
        &self,
        room_id: &Arc<str>,
        name: &str,
        image: Option<&(String, ExistingImage)>,
        pack: &mut PackRef,
    ) -> Result<(), String> {
        let action = "create the emoji pack";
        let parsed = parse_room(room_id, action)?;
        let room = self
            .client
            .get_room(&parsed)
            .ok_or_else(|| Error::text(action, format!("{room_id} is not a known room")))?;
        let _guard = self.lock.lock().await;
        self.loader.forget(&parsed);
        let states = self.loader.states(&room).await?;
        let live = |key: &str| {
            states
                .iter()
                .any(|state| state.state_key == key && !library::is_deleted(state))
        };
        let state_key = if live(DEFAULT_PACK_KEY) {
            unique_shortcode(&slug(name), live)
        } else {
            DEFAULT_PACK_KEY.to_string()
        };
        *pack = PackRef::Room {
            room_id: room_id.clone(),
            state_key: state_key.into(),
        };
        let mut content = json!({ "pack": { "display_name": name.trim() }, "images": {} });
        if let Some((shortcode, image)) = image {
            content["images"][shortcode] = image.entry();
        }
        Ok(write(&self.client, pack, &content).await?)
    }

    async fn upload_all(
        &self,
        files: Vec<(String, PathBuf)>,
        report: &mut EditReport,
    ) -> Vec<(String, Value)> {
        let total = files.len();
        send(&self.events, EmojiEvent::Progress { done: 0, total });
        let client = &self.client;
        let mut uploads = stream::iter(files)
            .map(|(code, path)| async move {
                let result = upload(client, &path).await;
                (code, result)
            })
            .buffered(UPLOAD_CONCURRENCY);
        let mut entries = Vec::new();
        let mut done = 0;
        while let Some((code, result)) = uploads.next().await {
            done += 1;
            send(&self.events, EmojiEvent::Progress { done, total });
            match result {
                Ok(image) => entries.push((code, image)),
                Err(reason) => report.failed.push((code.into(), reason.into())),
            }
        }
        entries
    }

    fn finish(&self, mut report: EditReport, result: Result<(), String>, touched: &[&PackRef]) {
        report.error = result.err().map(Arc::from);
        for pack in touched {
            if let PackRef::Room { room_id, .. } = pack
                && let Ok(room_id) = OwnedRoomId::try_from(&**room_id)
            {
                self.loader.forget(&room_id);
            }
        }
        send(&self.events, EmojiEvent::PacksChanged);
        send(&self.events, EmojiEvent::Edited(Arc::new(report)));
    }
}

impl From<Error> for String {
    fn from(error: Error) -> Self {
        error.to_string()
    }
}
