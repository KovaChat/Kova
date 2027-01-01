mod cut;
pub(crate) mod decode;
mod draft;
mod edit;
mod packs;
mod play;

use std::sync::Arc;

use matrix_sdk::Client;
use matrix_sdk_ui::spaces::SpaceService;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, UploadSource, engine::Signal, outbox::Outbox};
use draft::Drafts;

pub use draft::SoundDraft;

pub(crate) use packs::WRITTEN_EVENT as PACK_EVENT;
pub(crate) use play::{Files, Limits, PlayMessage, TOPICS, load};

pub(crate) const MAX_BYTES: usize = 1024 * 1024;
pub const MAX_SOUND_SECONDS: usize = 15;
const LOAD_ACTION: &str = "load the sounds";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    pub shortcode: Arc<str>,
    pub name: Arc<str>,
    pub url: Arc<str>,
    pub emoji: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundPack {
    pub room_id: Arc<str>,
    pub state_key: Arc<str>,
    pub name: Arc<str>,
    pub sounds: Vec<Sound>,
    pub can_edit: bool,
    pub everywhere: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundPlace {
    pub room_id: Arc<str>,
    pub pack_room_id: Arc<str>,
    pub state_key: Arc<str>,
}

#[derive(Debug)]
pub enum SoundCommand {
    Load(Arc<str>),
    Open(UploadSource),
    Close,
    Preview {
        start_ms: u64,
        end_ms: u64,
    },
    PreviewSound(Sound),
    StopPreview,
    Save {
        place: SoundPlace,
        name: String,
        emoji: Option<String>,
        start_ms: u64,
        end_ms: u64,
    },
    Edit {
        place: SoundPlace,
        shortcode: Arc<str>,
        name: String,
        emoji: Option<String>,
    },
    Remove {
        place: SoundPlace,
        shortcode: Arc<str>,
    },
    SetEverywhere {
        place: SoundPlace,
        on: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Soundboard {
    pub room_id: Arc<str>,
    pub packs: Vec<SoundPack>,
    pub can_add: bool,
}

#[derive(Clone, Debug)]
pub enum SoundEvent {
    Board(Soundboard),
    Opened(Option<SoundDraft>),
    Previewing(bool),
    Saved(bool),
}

pub(crate) struct Sounds {
    client: Client,
    spaces: Arc<SpaceService>,
    events: UnboundedSender<Event>,
    signals: UnboundedSender<Signal>,
    outbox: Outbox,
    drafts: Drafts,
    files: Files,
}

impl Sounds {
    pub fn new(
        client: Client,
        spaces: Arc<SpaceService>,
        events: UnboundedSender<Event>,
        signals: UnboundedSender<Signal>,
    ) -> Self {
        Self {
            client,
            spaces,
            events,
            signals,
            outbox: Outbox::new(),
            drafts: Drafts::default(),
            files: Files::default(),
        }
    }

    pub fn handle(&self, command: SoundCommand) {
        match command {
            SoundCommand::Load(room_id) => self.show(room_id),
            SoundCommand::Open(source) => self.open(source),
            SoundCommand::Close => self.drafts.set(None),
            SoundCommand::Preview { start_ms, end_ms } => {
                let part = self.drafts.get().map(|draft| draft.part(start_ms, end_ms));
                self.preview(part);
            }
            SoundCommand::StopPreview => self.preview(None),
            SoundCommand::PreviewSound(sound) => {
                let (client, files) = (self.client.clone(), self.files.clone());
                let signals = self.signals.clone();
                kova_platform::task::spawn(async move {
                    let samples = load(&client, &files, sound.url.to_string()).await;
                    let _ = signals.send(Signal::PreviewSound(samples));
                });
            }
            SoundCommand::Save {
                place,
                name,
                emoji,
                start_ms,
                end_ms,
            } => self.save(place, name, emoji, start_ms, end_ms),
            SoundCommand::Edit {
                place,
                shortcode,
                name,
                emoji,
            } => {
                let (client, events) = (self.client.clone(), self.events.clone());
                let room_id = place.room_id.clone();
                self.change(room_id, async move {
                    let saved =
                        edit::edit(&client, &place, &shortcode, &name, emoji.as_deref()).await;
                    let _ = events.send(Event::Sounds(SoundEvent::Saved(saved.is_ok())));
                    saved
                });
            }
            SoundCommand::Remove { place, shortcode } => {
                let client = self.client.clone();
                let room_id = place.room_id.clone();
                self.change(room_id, async move {
                    edit::remove(&client, &place, &shortcode).await
                });
            }
            SoundCommand::SetEverywhere { place, on } => {
                let client = self.client.clone();
                let room_id = place.room_id.clone();
                self.change(room_id, async move {
                    edit::set_everywhere(&client, &place, on).await
                });
            }
        }
    }

    fn preview(&self, samples: Option<Vec<i16>>) {
        let _ = self.signals.send(Signal::PreviewSound(samples));
    }

    fn open(&self, source: UploadSource) {
        let (drafts, events) = (self.drafts.clone(), self.events.clone());
        self.outbox.push(async move {
            let draft = match draft::open(source).await {
                Ok((draft, opened)) => {
                    drafts.set(Some(Arc::new(opened)));
                    Some(draft)
                }
                Err(error) => {
                    let _ = events.send(Event::Failed(error));
                    None
                }
            };
            let _ = events.send(Event::Sounds(SoundEvent::Opened(draft)));
        });
    }

    fn save(
        &self,
        place: SoundPlace,
        name: String,
        emoji: Option<String>,
        start_ms: u64,
        end_ms: u64,
    ) {
        let Some(draft) = self.drafts.get() else {
            return;
        };
        let (client, events) = (self.client.clone(), self.events.clone());
        let (room_id, drafts) = (place.room_id.clone(), self.drafts.clone());
        self.change(room_id, async move {
            let upload =
                kova_platform::task::spawn_blocking(move || draft.upload(start_ms, end_ms)).await;
            let saved = match upload {
                Ok(Ok(upload)) => edit::add(&client, &place, upload, &name, emoji.as_deref()).await,
                Ok(Err(error)) => Err(error),
                Err(error) => Err(Error::matrix("save the sound")(&error)),
            };
            if saved.is_ok() {
                drafts.set(None);
            }
            let _ = events.send(Event::Sounds(SoundEvent::Saved(saved.is_ok())));
            saved
        });
    }

    fn change(
        &self,
        room_id: Arc<str>,
        work: impl Future<Output = Result<(), Error>> + matrix_sdk::SendOutsideWasm + 'static,
    ) {
        let events = self.events.clone();
        self.outbox.push(async move {
            if let Err(error) = work.await {
                let _ = events.send(Event::Failed(error));
            }
        });
        self.show(room_id);
    }

    fn show(&self, room_id: Arc<str>) {
        let (client, spaces) = (self.client.clone(), self.spaces.clone());
        let events = self.events.clone();
        self.outbox.push(async move {
            let _ = events.send(match board(&client, &spaces, room_id).await {
                Ok(board) => Event::Sounds(SoundEvent::Board(board)),
                Err(error) => Event::Failed(error),
            });
        });
    }
}

async fn board(
    client: &Client,
    spaces: &SpaceService,
    room_id: Arc<str>,
) -> Result<Soundboard, Error> {
    let packs = packs::load(client, spaces, &room_id).await?;
    let room = matrix_sdk::ruma::RoomId::parse(&*room_id)
        .ok()
        .and_then(|id| client.get_room(&id));
    let can_add = match room {
        Some(room) => packs::can_edit(&room).await,
        None => false,
    };
    Ok(Soundboard {
        room_id,
        packs,
        can_add,
    })
}
