use std::{future::Future, path::PathBuf, sync::Arc, time::Duration};

use matrix_sdk::{
    Client, reqwest,
    ruma::{events::AnyGlobalAccountDataEvent, serde::Raw},
};
use tokio::sync::{Semaphore, mpsc::UnboundedSender};

use crate::{
    Error, Event,
    outbox::Outbox,
    vault::{self, Vault},
    web,
    working::Working,
};

use super::{
    Gif, GifCommand, GifError, GifEvent, ImportReport,
    account::Remote,
    chunks::{Packed, pack},
    embed,
    import::{self, Export, Resolved},
    klipy::Klipy,
    library::GifLibrary,
    media,
    private::{PrivateGifs, SYNC_ACTION, VAULT_PREFIX},
    shared::{self, Choice, Stamp},
    uploads::Uploads,
};

const FLUSH_DELAY: Duration = Duration::from_secs(1);
const RETRY_DELAY: Duration = Duration::from_secs(30);
const SETTLE_DELAY: Duration = Duration::from_secs(1);
const CONCURRENT_PREVIEWS: usize = 6;

pub(super) enum Message {
    Command {
        command: GifCommand,
        room_id: Option<Arc<str>>,
    },
    Remote(Raw<AnyGlobalAccountDataEvent>),
    Loaded(Result<Remote, Error>),
    Reload,
    Pulled(Option<Vec<(u8, String)>>),
    Settled,
    Flush,
    Parsed(Result<Export, GifError>),
    Resolved {
        resolved: Vec<Resolved>,
        report: ImportReport,
    },
}

pub(super) struct Actor {
    client: Client,
    http: reqwest::Client,
    klipy: Klipy,
    events: UnboundedSender<Event>,
    inbox: UnboundedSender<Message>,
    library: Arc<GifLibrary>,
    stamp: Option<Stamp>,
    local: Option<PathBuf>,
    remote: Option<Remote>,
    early_updates: Vec<Raw<AnyGlobalAccountDataEvent>>,
    dirty: bool,
    flush_scheduled: bool,
    importing: bool,
    settling: bool,
    previews: Arc<Semaphore>,
    uploads: Uploads,
    outbox: Outbox,
    private: PrivateGifs,
    vault: Vault,
    synced: bool,
}

impl Actor {
    pub fn new(
        client: Client,
        events: UnboundedSender<Event>,
        inbox: UnboundedSender<Message>,
    ) -> Self {
        let http = client.http_client().raw().clone();
        Self {
            klipy: Klipy::new(http.clone()),
            http,
            client,
            events,
            inbox,
            library: Arc::default(),
            stamp: None,
            local: shared::path(),
            remote: None,
            early_updates: Vec::new(),
            dirty: false,
            flush_scheduled: false,
            importing: false,
            settling: false,
            previews: Arc::new(Semaphore::new(CONCURRENT_PREVIEWS)),
            uploads: Uploads::default(),
            outbox: Outbox::new(),
            private: PrivateGifs::default(),
            vault: Vault::new(VAULT_PREFIX, SYNC_ACTION),
            synced: false,
        }
    }

    pub async fn run(mut self, mut receiver: tokio::sync::mpsc::UnboundedReceiver<Message>) {
        if let Some(path) = &self.local
            && let Some((library, stamp)) = shared::load(path).await
        {
            self.library = Arc::new(library);
            self.stamp = Some(stamp);
        }
        self.private = PrivateGifs::load(&self.client).await;
        if self.stamp.is_some() || !self.private.is_empty() {
            self.private
                .put(Arc::make_mut(&mut self.library), self.synced);
            self.emit(GifEvent::Library(self.library.clone()));
        }
        self.load();
        self.pull(vault::all());
        while let Some(message) = receiver.recv().await {
            self.receive(message).await;
        }
    }

    async fn receive(&mut self, message: Message) {
        match message {
            Message::Command { command, room_id } => self.command(command, room_id),
            Message::Remote(event) if private_bucket(&event).is_some() => {
                self.pull(private_bucket(&event).into_iter().collect());
            }
            Message::Pulled(None) => {}
            Message::Pulled(Some(pulled)) => {
                self.private.observe(&self.library);
                let changed = self.vault.received(&mut self.private, pulled);
                if changed || !self.synced {
                    self.synced = true;
                    self.show_private();
                }
                self.dirty = true;
                self.schedule_flush();
            }
            Message::Remote(event) => match &mut self.remote {
                Some(remote) => {
                    if remote.apply(&event) && !self.settling {
                        self.settling = true;
                        self.after(SETTLE_DELAY, Message::Settled);
                    }
                }
                None => self.early_updates.push(event),
            },
            Message::Settled => {
                self.settling = false;
                let Some(remote) = &self.remote else {
                    return;
                };
                let library = remote.library();
                if let Choice::Remote(stamp) =
                    shared::choose(self.stamp, remote.stamp(), library.is_empty())
                {
                    self.adopt(library, stamp).await;
                }
            }
            Message::Loaded(Ok(mut remote)) => {
                for event in self.early_updates.drain(..) {
                    remote.apply(&event);
                }
                let library = remote.library();
                let choice = shared::choose(self.stamp, remote.stamp(), library.is_empty());
                self.remote = Some(remote);
                match choice {
                    Choice::Remote(stamp) => self.adopt(library, stamp).await,
                    Choice::Local => {
                        self.dirty = true;
                        self.schedule_flush();
                    }
                    Choice::Same => {}
                }
            }
            Message::Loaded(Err(error)) => {
                let _ = self.events.send(Event::Failed(error));
                self.after(RETRY_DELAY, Message::Reload);
            }
            Message::Reload => self.load(),
            Message::Flush => self.flush().await,
            Message::Parsed(Ok(export)) => {
                let report = import::merge(Arc::make_mut(&mut self.library), export);
                self.changed();
                let pending = import::pending(&self.library);
                let (client, http, klipy) =
                    (self.client.clone(), self.http.clone(), self.klipy.clone());
                let events = self.events.clone();
                self.reply(async move {
                    let resolved = import::resolve(client, http, klipy, pending, events).await;
                    Message::Resolved { resolved, report }
                });
            }
            Message::Parsed(Err(error)) => {
                self.importing = false;
                self.emit(GifEvent::Imported(Err(error)));
            }
            Message::Resolved {
                resolved,
                mut report,
            } => {
                import::apply(Arc::make_mut(&mut self.library), resolved, &mut report);
                self.changed();
                self.importing = false;
                self.emit(GifEvent::Imported(Ok(report)));
            }
        }
    }

    fn command(&mut self, command: GifCommand, room_id: Option<Arc<str>>) {
        match command {
            GifCommand::LoadLibrary => {
                if !self.synced {
                    self.pull(vault::all());
                }
                self.emit(GifEvent::Library(self.library.clone()));
            }
            GifCommand::SetFavorite { gifs, favorite } => self.edit(|library| {
                for gif in &gifs {
                    library.set_favorite(gif, favorite);
                }
            }),
            GifCommand::CreateTag { name, gifs } => self.edit(|library| {
                if let Some(tag) = library.create_tag(&name) {
                    library.set_tag(tag, &gifs, true);
                }
            }),
            GifCommand::SetTag { tag, gifs, enabled } => self.edit(|library| {
                if let Some(tag) = library.find_tag(&tag) {
                    library.set_tag(tag, &gifs, enabled);
                }
            }),
            GifCommand::RenameTag { tag, name } => self.edit(|library| {
                if let Some(tag) = library.find_tag(&tag) {
                    library.rename_tag(tag, &name);
                }
            }),
            GifCommand::DeleteTag(tag) => self.edit(|library| {
                if let Some(tag) = library.find_tag(&tag) {
                    library.delete_tag(tag);
                }
            }),
            GifCommand::FavoriteMedia {
                media,
                width,
                height,
            } => {
                let gif = if media.is_encrypted() {
                    Gif::encrypted(media, width, height, self.synced)
                } else {
                    Gif {
                        url: media.key.clone(),
                        src: media.key,
                        width,
                        height,
                        klipy_slug: None,
                        unavailable: false,
                        encrypted: None,
                    }
                };
                self.edit(|library| library.set_favorite(&gif, true));
            }
            GifCommand::SetTagHidden { tag, hidden } => self.edit(|library| {
                if let Some(tag) = library.find_tag(&tag) {
                    library.set_hidden(tag, hidden);
                }
            }),
            GifCommand::SetTileSize(size) => self.edit(|library| library.set_tile_size(size)),
            GifCommand::SetKlipyKey(key) => self.klipy.set_key(key.as_deref()),
            GifCommand::ClearRecent => self.edit(GifLibrary::clear_recent),
            GifCommand::DeleteAll => self.edit(GifLibrary::clear),
            GifCommand::Send {
                gif,
                query,
                thread_id,
            } => self.send(gif, query, room_id, thread_id),
            GifCommand::Klipy {
                id,
                query,
                page,
                per_page,
            } => {
                let klipy = self.klipy.clone();
                self.notify(async move {
                    let result = klipy.page(&query, page, per_page).await;
                    Some(GifEvent::Klipy { id, page, result })
                });
            }
            GifCommand::KlipyCategories => {
                let klipy = self.klipy.clone();
                self.notify(async move { klipy.categories().await.ok().map(GifEvent::Categories) });
            }
            GifCommand::KlipySuggestions { id, query } => {
                let klipy = self.klipy.clone();
                self.notify(async move {
                    let suggestions = klipy.suggestions(&query).await.unwrap_or_default();
                    Some(GifEvent::Suggestions { id, suggestions })
                });
            }
            GifCommand::LoadEmbed(link) => {
                let (client, klipy) = (self.client.clone(), self.klipy.clone());
                let previews = self.previews.clone();
                self.notify(async move {
                    let embed = match (embed::video(&link.url), web::client()) {
                        (None, Some(http)) if link.pictures => {
                            let _permit = previews.acquire().await.ok()?;
                            embed::resolve(&client, http, &klipy, &link.url).await
                        }
                        (video, _) => video,
                    };
                    Some(GifEvent::Embed { link, embed })
                });
            }
            GifCommand::LoadPreview(src) => {
                let (client, http) = (self.client.clone(), self.http.clone());
                let previews = self.previews.clone();
                let encrypted = self.library.encrypted_media(&src);
                self.notify(async move {
                    let _permit = previews.acquire().await.ok()?;
                    let bytes = media::preview(&client, &http, &src, encrypted)
                        .await
                        .map(Arc::from);
                    Some(GifEvent::Preview { src, bytes })
                });
            }
            GifCommand::Import(path) => {
                if self.importing {
                    return;
                }
                self.importing = true;
                self.reply(async move {
                    Message::Parsed(match kova_platform::async_fs::read(&path).await {
                        Ok(bytes) => import::parse(&bytes),
                        Err(error) => Err(GifError::Import(error.to_string())),
                    })
                });
            }
        }
    }

    fn send(
        &mut self,
        gif: Gif,
        query: String,
        room_id: Option<Arc<str>>,
        thread_id: Option<Arc<str>>,
    ) {
        self.edit(|library| library.push_recent(gif.clone()));
        if let Some(slug) = gif.klipy_slug.clone() {
            let klipy = self.klipy.clone();
            kova_platform::task::spawn(async move { klipy.share(&slug, &query).await });
        }
        let Some(room_id) = room_id else {
            return;
        };
        let (client, http) = (self.client.clone(), self.http.clone());
        let events = self.events.clone();
        let uploads = self.uploads.clone();
        let working = Working::start("Sending the GIF", &events);
        self.outbox.push(async move {
            let _working = working;
            if let Err(error) = media::send(
                &client,
                &http,
                &room_id,
                thread_id.as_deref(),
                &gif,
                &uploads,
            )
            .await
            {
                let _ = events.send(Event::Failed(error));
            }
        });
    }

    fn edit(&mut self, change: impl FnOnce(&mut GifLibrary)) {
        change(Arc::make_mut(&mut self.library));
        self.changed();
    }

    fn changed(&mut self) {
        self.stamp = Some(Stamp::after(self.stamp));
        self.dirty = true;
        self.schedule_flush();
        self.emit(GifEvent::Library(self.library.clone()));
    }

    fn schedule_flush(&mut self) {
        if !self.flush_scheduled {
            self.flush_scheduled = true;
            self.after(FLUSH_DELAY, Message::Flush);
        }
    }

    async fn adopt(&mut self, mut library: GifLibrary, stamp: Option<Stamp>) {
        self.private.observe(&self.library);
        self.private.put(&mut library, self.synced);
        self.library = Arc::new(library);
        self.stamp = stamp;
        self.dirty = false;
        if stamp.is_some() {
            self.save_local(&pack(&self.library, stamp)).await;
        }
        self.emit(GifEvent::Library(self.library.clone()));
    }

    async fn flush(&mut self) {
        self.flush_scheduled = false;
        if !self.dirty {
            return;
        }
        self.flush_private().await;
        let packed = pack(&self.library, self.stamp);
        self.save_local(&packed).await;
        let Some(remote) = &mut self.remote else {
            return;
        };
        self.dirty = false;
        if let Err(error) = remote.write(&self.client, packed).await {
            let _ = self.events.send(Event::Failed(error));
            self.dirty = true;
            self.flush_scheduled = true;
            self.after(RETRY_DELAY, Message::Flush);
        }
    }

    async fn flush_private(&mut self) {
        self.private.observe(&self.library);
        if self.private.is_empty() {
            return;
        }
        match self.vault.push(&self.client, &mut self.private).await {
            Ok(synced) if synced != self.synced => {
                self.synced = synced;
                self.show_private();
            }
            Ok(_) => {}
            Err(error) => {
                let _ = self.events.send(Event::Failed(error));
            }
        }
        if let Err(error) = self.private.save(&self.client).await {
            let _ = self.events.send(Event::Failed(error));
        }
    }

    fn show_private(&mut self) {
        self.private
            .put(Arc::make_mut(&mut self.library), self.synced);
        self.emit(GifEvent::Library(self.library.clone()));
    }

    fn pull(&self, buckets: Vec<u8>) {
        let client = self.client.clone();
        self.reply(
            async move { Message::Pulled(Vault::pull(&client, VAULT_PREFIX, buckets).await) },
        );
    }

    async fn save_local(&self, packed: &Packed) {
        if let Some(path) = &self.local
            && let Err(error) = shared::save(path, packed).await
        {
            let _ = self.events.send(Event::Failed(error));
        }
    }

    fn load(&self) {
        let client = self.client.clone();
        self.reply(async move { Message::Loaded(Remote::load(&client).await) });
    }

    fn after(&self, delay: Duration, message: Message) {
        self.reply(async move {
            kova_platform::time::sleep(delay).await;
            message
        });
    }

    fn reply(&self, work: impl Future<Output = Message> + matrix_sdk::SendOutsideWasm + 'static) {
        let inbox = self.inbox.clone();
        kova_platform::task::spawn(async move {
            let _ = inbox.send(work.await);
        });
    }

    fn notify(
        &self,
        work: impl Future<Output = Option<GifEvent>> + matrix_sdk::SendOutsideWasm + 'static,
    ) {
        let events = self.events.clone();
        kova_platform::task::spawn(async move {
            if let Some(event) = work.await {
                let _ = events.send(Event::Gifs(event));
            }
        });
    }

    fn emit(&self, event: GifEvent) {
        let _ = self.events.send(Event::Gifs(event));
    }
}

fn private_bucket(event: &Raw<AnyGlobalAccountDataEvent>) -> Option<u8> {
    let event_type: String = event.get_field("type").ok()??;
    vault::bucket_of_type(VAULT_PREFIX, &event_type)
}
