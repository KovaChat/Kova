mod choices;
mod conceal;
mod config;
mod curtain;
mod redraw;

use std::sync::{Arc, Mutex, MutexGuard};

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room,
    event_handler::EventHandlerDropGuard,
    ruma::{
        OwnedRoomId, RoomId,
        events::{
            AnyGlobalAccountDataEvent, AnyRoomAccountDataEvent, RoomAccountDataEventType,
            room::join_rules::SyncRoomJoinRulesEvent,
        },
        serde::Raw,
    },
};
use rustc_hash::FxHashMap;
use serde_json::{Value, json};
use tokio::{
    sync::mpsc::UnboundedSender,
    sync::{broadcast, watch},
};

use crate::{Error, Event, MessageId, account_data, sync::Reachable};
use choices::Choices;
use config::{Config, MEDIA, STABLE, Scope, TYPES, UNSTABLE};

pub(crate) use curtain::Curtain;
pub(crate) use redraw::{next_change, redrawn};

const SAVE_ACTION: &str = "save the setting";
const KNOWN_KEY: &[u8] = b"dev.kova.media_previews_known";
const CHANGES: usize = 32;

#[cfg(not(target_family = "wasm"))]
static CURRENT: Mutex<Option<Previews>> = Mutex::new(None);
// A page has one thread, and what the SDK keeps there can't leave it.
#[cfg(target_family = "wasm")]
thread_local!(static CURRENT: &'static Mutex<Option<Previews>> = Box::leak(Box::default()));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaPreviews {
    #[default]
    Everywhere,
    PrivateRooms,
    Never,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoomMediaPreviews {
    #[default]
    LikeOthers,
    Show,
    Hide,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaVisibility {
    #[default]
    None,
    Shown,
    Hidden,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaPreviewSettings {
    pub media: MediaPreviews,
    pub invite_pictures: bool,
    pub rooms: FxHashMap<Arc<str>, RoomMediaPreviews>,
}

#[derive(Debug)]
pub enum MediaPreviewCommand {
    SetMedia(MediaPreviews),
    SetInvitePictures(bool),
    SetRoom {
        room_id: Arc<str>,
        previews: RoomMediaPreviews,
    },
    Show {
        id: MessageId,
        show: bool,
    },
}

#[derive(Clone, Debug)]
pub(crate) enum Change {
    Everything,
    Invites,
    Message(Arc<str>),
}

struct Inner {
    known: bool,
    global: Scope,
    rooms: FxHashMap<OwnedRoomId, Scope>,
    choices: Choices,
}

#[derive(Clone)]
pub(crate) struct Previews {
    client: Client,
    events: UnboundedSender<Event>,
    inner: Arc<Mutex<Inner>>,
    ready: Arc<watch::Sender<bool>>,
    changes: broadcast::Sender<Change>,
}

pub(crate) struct PreviewsTask {
    pub previews: Previews,
    task: JoinHandle<()>,
    _handlers: [EventHandlerDropGuard; 3],
}

impl Drop for PreviewsTask {
    fn drop(&mut self) {
        self.task.abort();
        *current_slot() = None;
    }
}

fn current_slot() -> MutexGuard<'static, Option<Previews>> {
    #[cfg(not(target_family = "wasm"))]
    let current = &CURRENT;
    #[cfg(target_family = "wasm")]
    let current = CURRENT.with(|current| *current);
    current.lock().expect("media previews lock is not poisoned")
}

pub(crate) fn current() -> Option<Previews> {
    current_slot().clone()
}

pub(crate) fn shows_invite_pictures() -> bool {
    current().is_some_and(|previews| previews.lock().invite_pictures())
}

// Nobody in the room agreed on these pictures with you, so a room you haven't joined
// follows the setting for pictures by its join rule.
pub(crate) fn shows_picture_of(join_rule: Option<&str>) -> bool {
    current().is_some_and(|previews| {
        let inner = previews.lock();
        inner.known && config::shows(&inner.global.now(), &Config::default(), join_rule)
    })
}

impl Inner {
    fn invite_pictures(&self) -> bool {
        self.known && self.global.now().invites.unwrap_or(true)
    }
}

impl PreviewsTask {
    pub async fn start(
        client: &Client,
        reachable: Reachable,
        events: UnboundedSender<Event>,
    ) -> Self {
        let previews = Previews {
            client: client.clone(),
            events,
            inner: Arc::new(Mutex::new(Inner {
                known: false,
                global: Scope::default(),
                rooms: FxHashMap::default(),
                choices: Choices::load(client).await,
            })),
            ready: Arc::new(watch::Sender::new(false)),
            changes: broadcast::Sender::new(CHANGES),
        };
        *current_slot() = Some(previews.clone());
        let (global, rooms, rules) = (previews.clone(), previews.clone(), previews.clone());
        let handlers = [
            client.add_event_handler(move |event: Raw<AnyGlobalAccountDataEvent>| {
                if let Some((kind, config)) = changed(event.cast_ref_unchecked()) {
                    global.global_changed(kind, config);
                }
                async {}
            }),
            client.add_event_handler(move |event: Raw<AnyRoomAccountDataEvent>, room: Room| {
                if let Some((kind, config)) = changed(event.cast_ref_unchecked()) {
                    rooms.room_changed(&room, kind, config);
                }
                async {}
            }),
            client.add_event_handler(move |_: SyncRoomJoinRulesEvent| {
                rules.join_rule_changed();
                async {}
            }),
        ];
        Self {
            _handlers: handlers.map(|handler| client.event_handler_drop_guard(handler)),
            task: kova_platform::task::spawn(previews.clone().load(reachable)),
            previews,
        }
    }
}

fn changed(event: &Raw<Value>) -> Option<(&'static str, Config)> {
    let found: String = event.get_field("type").ok()??;
    let kind = TYPES.into_iter().find(|kind| *kind == found)?;
    Some((kind, Config::parse(&event.get_field("content").ok()??)))
}

impl Previews {
    async fn load(self, mut reachable: Reachable) {
        let mut scope = Scope::default();
        for kind in TYPES {
            scope.set(kind, self.stored(kind).await);
        }
        if scope == Scope::default() && !self.is_known_as_unset().await {
            while !self.ask(&mut scope).await {
                if reachable.wait().await.is_none() {
                    return;
                }
            }
        }
        {
            let mut inner = self.lock();
            inner.global.fill(scope);
            inner.known = true;
        }
        self.ready.send_replace(true);
        for room in self.client.joined_rooms() {
            self.load_room(&room).await;
        }
        self.announce(Change::Everything);
    }

    async fn stored(&self, kind: &'static str) -> Option<Config> {
        let account = self.client.account();
        let raw = account.account_data_raw(kind.into()).await.ok()??;
        let content: Value = raw.deserialize_as_unchecked().ok()?;
        Some(Config::parse(&content))
    }

    async fn is_known_as_unset(&self) -> bool {
        let store = self.client.state_store();
        matches!(store.get_custom_value(KNOWN_KEY).await, Ok(Some(_)))
    }

    async fn ask(&self, scope: &mut Scope) -> bool {
        for kind in TYPES {
            match self.client.account().fetch_account_data(kind.into()).await {
                Ok(raw) => {
                    let content = raw.and_then(|raw| raw.deserialize_as_unchecked().ok());
                    scope.set(kind, content.map(|content| Config::parse(&content)));
                }
                Err(_) => return false,
            }
        }
        let store = self.client.state_store();
        let _ = store.set_custom_value(KNOWN_KEY, vec![1]).await;
        true
    }

    async fn load_room(&self, room: &Room) {
        if self.lock().rooms.contains_key(room.room_id()) {
            return;
        }
        let mut scope = Scope::default();
        for kind in TYPES {
            let kind_of_room = RoomAccountDataEventType::from(kind);
            if let Ok(Some(raw)) = room.account_data(kind_of_room).await
                && let Ok(Some(content)) = raw.get_field::<Value>("content")
            {
                scope.set(kind, Some(Config::parse(&content)));
            }
        }
        let mut inner = self.lock();
        let known = inner.rooms.entry(room.room_id().to_owned()).or_default();
        known.fill(scope);
    }

    pub async fn prepare(&self, room: &Room) {
        let mut ready = self.ready.subscribe();
        let _ = ready.wait_for(|ready| *ready).await;
        self.load_room(room).await;
    }

    pub fn changes(&self) -> broadcast::Receiver<Change> {
        self.changes.subscribe()
    }

    pub fn shows(&self, room: Option<&RoomId>, join_rule: Option<&str>) -> bool {
        let inner = self.lock();
        let own = room
            .and_then(|room| inner.rooms.get(room))
            .map(Scope::now)
            .unwrap_or_default();
        inner.known && config::shows(&inner.global.now(), &own, join_rule)
    }

    pub fn choice(&self, event_id: &str) -> Option<bool> {
        self.lock().choices.get(event_id)
    }

    fn global_changed(&self, kind: &'static str, config: Config) {
        let (changed, invites, mirror) = {
            let mut inner = self.lock();
            let before = inner.global.now();
            let mirror = inner.global.changed(kind, config);
            let now = inner.global.now();
            (before != now, before.invites != now.invites, mirror)
        };
        if let Some(config) = mirror {
            let previews = self.clone();
            kova_platform::task::spawn(async move {
                let write = |content: &mut Value| config.write_to(content);
                let _ = previews.write_global(&[STABLE], write).await;
            });
        }
        if changed {
            self.announce(Change::Everything);
        }
        if invites {
            let _ = self.changes.send(Change::Invites);
        }
    }

    fn room_changed(&self, room: &Room, kind: &'static str, config: Config) {
        let (changed, mirror) = {
            let mut inner = self.lock();
            let scope = inner.rooms.entry(room.room_id().to_owned()).or_default();
            let before = scope.now();
            let mirror = scope.changed(kind, config);
            (before != scope.now(), mirror)
        };
        if let Some(config) = mirror {
            let room = room.clone();
            kova_platform::task::spawn(async move {
                let write = |content: &mut Value| config.write_to(content);
                let _ = write_room(&room, &[STABLE], write).await;
            });
        }
        if changed {
            self.announce(Change::Everything);
        }
    }

    fn join_rule_changed(&self) {
        if self.lock().global.now().media == Some(MediaPreviews::PrivateRooms) {
            self.announce(Change::Everything);
        }
    }

    fn announce(&self, change: Change) {
        let _ = self
            .events
            .send(Event::MediaPreviews(Arc::new(self.settings())));
        let _ = self.changes.send(change);
    }

    fn settings(&self) -> MediaPreviewSettings {
        let inner = self.lock();
        let now = inner.global.now();
        let rooms = inner.rooms.iter().filter_map(|(room_id, scope)| {
            let own = scope.now();
            own.media?;
            let room = self.client.get_room(room_id);
            let rule = room.as_ref().and_then(|room| room.join_rule());
            let shows = config::shows(&now, &own, rule.as_ref().map(|rule| rule.as_str()));
            let previews = if shows {
                RoomMediaPreviews::Show
            } else {
                RoomMediaPreviews::Hide
            };
            Some((Arc::from(room_id.as_str()), previews))
        });
        MediaPreviewSettings {
            media: now.media.unwrap_or_default(),
            invite_pictures: now.invites.unwrap_or(true),
            rooms: rooms.collect(),
        }
    }

    pub async fn run(&self, command: MediaPreviewCommand) -> Result<(), Error> {
        match command {
            MediaPreviewCommand::SetMedia(media) => {
                self.set_global(|config| config.media = Some(media)).await
            }
            MediaPreviewCommand::SetInvitePictures(shown) => {
                self.set_global(|config| config.invites = Some(shown)).await
            }
            MediaPreviewCommand::SetRoom { room_id, previews } => {
                self.set_room(&room_id, previews).await
            }
            MediaPreviewCommand::Show { id, show } => {
                let Some(event_id) = id.event_id() else {
                    return Ok(());
                };
                let saved = {
                    let mut inner = self.lock();
                    inner.choices.set(event_id, show);
                    inner.choices.to_bytes()
                };
                let _ = self.changes.send(Change::Message(event_id.into()));
                Choices::save(&self.client, saved).await;
                Ok(())
            }
        }
    }

    async fn set_global(&self, change: impl Fn(&mut Config)) -> Result<(), Error> {
        self.write_global(&TYPES, |content| {
            let mut config = Config::default();
            change(&mut config);
            config.write_to(content);
        })
        .await
    }

    async fn write_global(
        &self,
        kinds: &[&'static str],
        change: impl Fn(&mut Value),
    ) -> Result<(), Error> {
        let mut content = json!({});
        for kind in [UNSTABLE, STABLE] {
            let found = account_data::fetch(&self.client, kind, SAVE_ACTION).await?;
            if found.as_object().is_some_and(|found| !found.is_empty()) {
                content = found;
            }
        }
        change(&mut content);
        for kind in kinds {
            account_data::write(&self.client, kind, &content, SAVE_ACTION).await?;
            self.global_changed(kind, Config::parse(&content));
        }
        Ok(())
    }

    async fn set_room(&self, room_id: &str, previews: RoomMediaPreviews) -> Result<(), Error> {
        let room = RoomId::parse(room_id)
            .ok()
            .and_then(|room_id| self.client.get_room(&room_id))
            .ok_or_else(|| Error::text(SAVE_ACTION, "this room is not known"))?;
        let media = match previews {
            RoomMediaPreviews::LikeOthers => None,
            RoomMediaPreviews::Show => Some(MediaPreviews::Everywhere),
            RoomMediaPreviews::Hide => Some(MediaPreviews::Never),
        };
        let content = write_room(&room, &TYPES, |content| match media {
            Some(media) => Config {
                media: Some(media),
                invites: None,
            }
            .write_to(content),
            None => {
                content
                    .as_object_mut()
                    .and_then(|content| content.remove(MEDIA));
            }
        })
        .await?;
        for kind in TYPES {
            self.room_changed(&room, kind, Config::parse(&content));
        }
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .expect("media previews lock is not poisoned")
    }
}

async fn write_room(
    room: &Room,
    kinds: &[&'static str],
    change: impl Fn(&mut Value),
) -> Result<Value, Error> {
    let mut content = json!({});
    for kind in [UNSTABLE, STABLE] {
        if let Ok(Some(raw)) = room.account_data(kind.into()).await
            && let Ok(Some(found)) = raw.get_field::<Value>("content")
            && found.as_object().is_some_and(|found| !found.is_empty())
        {
            content = found;
        }
    }
    change(&mut content);
    for kind in kinds {
        let raw = Raw::new(&content).map_err(|error| Error::matrix(SAVE_ACTION)(&error))?;
        room.set_account_data_raw((*kind).into(), raw.cast_unchecked())
            .await
            .map_err(|error| Error::matrix(SAVE_ACTION)(&error))?;
    }
    Ok(content)
}
