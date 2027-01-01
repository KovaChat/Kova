mod batch;
mod edit;
mod library;
mod packs;
mod settings;
mod shortcode;
pub(crate) mod stickers;
mod text;
mod unicode;

use std::sync::Arc;

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room,
    event_handler::EventHandlerDropGuard,
    media::MediaThumbnailSettings,
    ruma::{
        OwnedRoomId, UInt,
        api::client::media::get_content_thumbnail::v3::Method,
        events::{AnyGlobalAccountDataEvent, AnySyncStateEvent, room::MediaSource},
        serde::Raw,
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use tokio::{
    sync::Mutex,
    sync::mpsc::{self, UnboundedSender},
};

use crate::{Error, Event, MediaRef, account_data, avatar, working};

const ENABLE_ACTION: &str = "change where the emoji pack is used";

pub use edit::{EditReport, ExistingImage, PackEdit};
pub use library::{ManagedPack, PackEntry, PackLibrary, PackRef, PackRoom, PackUsage};
pub use packs::{EmojiPack, RoomPacks};
pub use settings::{EmojiSettings, MAX_QUICK_REACTIONS};
pub use shortcode::{
    MAX_IMAGE_BYTES, ShortcodeProblem, is_image_file, shortcode_from_file_name, shortcode_problem,
    unique_shortcode,
};
pub use stickers::{Sticker, StickerPack};
pub use text::{expand_shortcodes, is_jumbo};
pub use unicode::{EmojiCategory, SKIN_TONES, search, tone_sample, unicode_shortcode};

pub(crate) use batch::object_entry;
pub(crate) use packs::{PackLoader, WRITTEN_EVENT as PACK_EVENT};
pub(crate) use text::{has_custom_candidates, mark_emoticons, message};

const MXC_PREFIX: &str = "mxc://";
const IMAGE_PIXELS: u32 = 96;

#[derive(Clone, Debug)]
pub struct Emoji {
    pub key: Arc<str>,
    pub shortcode: Option<Arc<str>>,
    pub media: Option<MediaRef>,
}

impl Emoji {
    pub fn from_key(key: &str, shortcode: Option<&str>) -> Self {
        let media = Self::custom_media(key);
        let shortcode = match (shortcode, &media) {
            (Some(shortcode), _) => Some(shortcode.trim_matches(':')),
            (None, None) => unicode::base_shortcode(key),
            (None, Some(_)) => None,
        };
        Self {
            key: key.into(),
            shortcode: shortcode.map(Arc::from),
            media,
        }
    }

    pub(crate) fn custom_media(key: &str) -> Option<MediaRef> {
        key.starts_with(MXC_PREFIX)
            .then(|| MediaRef::new(&MediaSource::Plain(key.into())))
    }
}

impl PartialEq for Emoji {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for Emoji {}

#[derive(Debug)]
pub enum EmojiCommand {
    LoadPacks(Arc<str>),
    LoadImage(MediaRef),
    Used(Emoji),
    SetFavorite {
        emoji: Emoji,
        on: bool,
    },
    SetQuickReactions(Vec<Emoji>),
    SetSkinTone(u8),
    EnablePack {
        pack: PackRef,
        on: bool,
    },
    LoadLibrary(Option<Arc<str>>),
    LoadFile(Arc<str>),
    EditPack {
        pack: PackRef,
        edits: Vec<PackEdit>,
    },
    CreatePack {
        room_id: Arc<str>,
        name: String,
        image: Option<(String, ExistingImage)>,
    },
    CopyEmoji {
        from: PackRef,
        to: PackRef,
        shortcodes: Vec<Arc<str>>,
        keep: bool,
    },
}

#[derive(Debug)]
pub enum EmojiEvent {
    Settings(Arc<EmojiSettings>),
    Packs {
        room_id: Arc<str>,
        packs: Arc<RoomPacks>,
    },
    PacksChanged,
    Image {
        key: Arc<str>,
        bytes: Option<Arc<[u8]>>,
    },
    Library {
        scope: Option<Arc<str>>,
        library: Arc<PackLibrary>,
    },
    Progress {
        done: usize,
        total: usize,
    },
    Edited(Arc<EditReport>),
}

pub(crate) struct Emojis {
    client: Client,
    loader: PackLoader,
    writes: Arc<Mutex<()>>,
    settings: UnboundedSender<settings::Message>,
    events: UnboundedSender<Event>,
    task: JoinHandle<()>,
    _handlers: [EventHandlerDropGuard; 2],
}

impl Emojis {
    pub fn start(
        client: &Client,
        spaces: Arc<SpaceService>,
        events: UnboundedSender<Event>,
    ) -> Self {
        let loader = PackLoader::new(client.clone(), spaces);
        let (settings, inbox) = mpsc::unbounded_channel();
        let state_handler = {
            let (loader, events) = (loader.clone(), events.clone());
            client.add_event_handler(move |event: Raw<AnySyncStateEvent>, room: Room| {
                if field(&event, "type").is_some_and(|kind| packs::ROOM_TYPES.contains(&&*kind)) {
                    loader.forget(room.room_id());
                    send(&events, EmojiEvent::PacksChanged);
                }
                async {}
            })
        };
        let account_handler = {
            let (settings, events) = (settings.clone(), events.clone());
            client.add_event_handler(move |event: Raw<AnyGlobalAccountDataEvent>| {
                let kind = field(&event, "type").unwrap_or_default();
                if packs::USER_TYPES.contains(&&*kind) || packs::ENABLED_TYPES.contains(&&*kind) {
                    send(&events, EmojiEvent::PacksChanged);
                } else if kind == settings::EVENT_TYPE
                    && let Ok(Some(content)) = event.get_field::<serde_json::Value>("content")
                {
                    let _ = settings.send(settings::Message::Remote(content));
                }
                async {}
            })
        };
        Self {
            _handlers: [
                client.event_handler_drop_guard(state_handler),
                client.event_handler_drop_guard(account_handler),
            ],
            task: kova_platform::task::spawn(settings::run(client.clone(), inbox, events.clone())),
            client: client.clone(),
            loader,
            writes: Arc::default(),
            settings,
            events,
        }
    }

    pub fn loader(&self) -> PackLoader {
        self.loader.clone()
    }

    pub fn handle(&self, command: EmojiCommand) {
        let client = self.client.clone();
        let events = self.events.clone();
        let working = working::start(&command, &events);
        match command {
            EmojiCommand::LoadPacks(room_id) => {
                let loader = self.loader.clone();
                kova_platform::task::spawn(async move {
                    let result = match OwnedRoomId::try_from(&*room_id) {
                        Ok(parsed) => loader.room_packs(&parsed).await,
                        Err(error) => Err(Error::matrix("load the emoji packs")(&error)),
                    };
                    let event = match result {
                        Ok(packs) => Event::Emoji(EmojiEvent::Packs {
                            room_id,
                            packs: Arc::new(packs),
                        }),
                        Err(error) => Event::Failed(error),
                    };
                    let _ = events.send(event);
                });
            }
            EmojiCommand::LoadImage(media) => {
                kova_platform::task::spawn(async move {
                    let mut settings = MediaThumbnailSettings::with_method(
                        Method::Scale,
                        UInt::from(IMAGE_PIXELS),
                        UInt::from(IMAGE_PIXELS),
                    );
                    settings.animated = true;
                    let bytes = avatar::picture(&client, &media, settings)
                        .await
                        .ok()
                        .flatten()
                        .map(Arc::from);
                    send(
                        &events,
                        EmojiEvent::Image {
                            key: media.key,
                            bytes,
                        },
                    );
                });
            }
            EmojiCommand::Used(emoji) => {
                let _ = self.settings.send(settings::Message::Used(emoji.clone()));
                self.update(move |settings| settings.record_use(emoji))
            }
            EmojiCommand::SetFavorite { emoji, on } => {
                self.update(move |settings| settings.set_favorite(emoji, on))
            }
            EmojiCommand::SetQuickReactions(reactions) => {
                self.update(move |settings| settings.set_quick_reactions(reactions))
            }
            EmojiCommand::SetSkinTone(tone) => {
                self.update(move |settings| settings.set_skin_tone(tone))
            }
            EmojiCommand::EnablePack { pack, on } => {
                let PackRef::Room { room_id, state_key } = pack else {
                    return;
                };
                kova_platform::task::spawn(async move {
                    let _working = working;
                    match account_data::enable_pack(
                        &client,
                        &packs::ENABLED_TYPES,
                        &room_id,
                        &state_key,
                        on,
                        ENABLE_ACTION,
                    )
                    .await
                    {
                        Ok(()) => send(&events, EmojiEvent::PacksChanged),
                        Err(error) => {
                            let _ = events.send(Event::Failed(error));
                        }
                    }
                });
            }
            EmojiCommand::LoadLibrary(scope) => {
                let loader = self.loader.clone();
                kova_platform::task::spawn(async move {
                    if scope.is_none() {
                        let library = Arc::new(library::personal(&loader).await);
                        send(
                            &events,
                            EmojiEvent::Library {
                                scope: None,
                                library,
                            },
                        );
                    }
                    let parsed = scope
                        .as_deref()
                        .map(OwnedRoomId::try_from)
                        .transpose()
                        .map_err(|error| Error::matrix("load the emoji packs")(&error));
                    let result = match parsed {
                        Ok(room_id) => library::load(&loader, room_id.as_deref()).await,
                        Err(error) => Err(error),
                    };
                    let event = match result {
                        Ok(library) => Event::Emoji(EmojiEvent::Library {
                            scope,
                            library: Arc::new(library),
                        }),
                        Err(error) => Event::Failed(error),
                    };
                    let _ = events.send(event);
                });
            }
            EmojiCommand::LoadFile(path) => {
                kova_platform::task::spawn(async move {
                    let bytes = match kova_platform::async_fs::metadata(&*path).await {
                        Ok(metadata) if metadata.len() <= MAX_IMAGE_BYTES => {
                            kova_platform::async_fs::read(&*path)
                                .await
                                .ok()
                                .map(Arc::from)
                        }
                        _ => None,
                    };
                    send(&events, EmojiEvent::Image { key: path, bytes });
                });
            }
            EmojiCommand::EditPack { pack, edits } => {
                let writer = self.writer();
                kova_platform::task::spawn(async move {
                    let _working = working;
                    writer.edit(pack, edits).await
                });
            }
            EmojiCommand::CreatePack {
                room_id,
                name,
                image,
            } => {
                let writer = self.writer();
                kova_platform::task::spawn(async move {
                    let _working = working;
                    writer.create(room_id, name, image).await
                });
            }
            EmojiCommand::CopyEmoji {
                from,
                to,
                shortcodes,
                keep,
            } => {
                let writer = self.writer();
                kova_platform::task::spawn(async move {
                    let _working = working;
                    writer.transfer(from, to, shortcodes, keep).await
                });
            }
        }
    }

    fn writer(&self) -> edit::Writer {
        edit::Writer {
            client: self.client.clone(),
            loader: self.loader.clone(),
            events: self.events.clone(),
            lock: self.writes.clone(),
        }
    }

    fn update(&self, change: impl FnOnce(&mut EmojiSettings) + Send + 'static) {
        let _ = self
            .settings
            .send(settings::Message::Local(Box::new(change)));
    }
}

impl Drop for Emojis {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn field<T>(event: &Raw<T>, name: &str) -> Option<String> {
    event.get_field::<String>(name).ok().flatten()
}

pub(crate) fn send(events: &UnboundedSender<Event>, event: EmojiEvent) {
    let _ = events.send(Event::Emoji(event));
}
