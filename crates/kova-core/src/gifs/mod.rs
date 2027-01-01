mod account;
mod actor;
mod chunks;
mod disk;
mod embed;
mod import;
mod klipy;
mod library;
mod media;
mod private;
mod shared;
mod uploads;

use std::{fmt, path::PathBuf, sync::Arc};

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client,
    event_handler::EventHandlerDropGuard,
    ruma::{events::AnyGlobalAccountDataEvent, serde::Raw},
};
use tokio::sync::mpsc::{self, UnboundedSender};

use crate::Event;

pub use embed::Embed;
pub use import::{ImportFailure, ImportReport};
pub use klipy::{KlipyCategory, KlipyPage};
pub use library::{
    Collection, EncryptedGif, Favorite, Gif, GifLibrary, MAX_TILE_SIZE, MIN_TILE_SIZE,
};

use actor::{Actor, Message};

#[derive(Debug)]
pub enum GifCommand {
    LoadLibrary,
    SetFavorite {
        gifs: Vec<Gif>,
        favorite: bool,
    },
    CreateTag {
        name: String,
        gifs: Vec<Gif>,
    },
    SetTag {
        tag: Arc<str>,
        gifs: Vec<Gif>,
        enabled: bool,
    },
    RenameTag {
        tag: Arc<str>,
        name: String,
    },
    DeleteTag(Arc<str>),
    FavoriteMedia {
        media: crate::MediaRef,
        width: u32,
        height: u32,
    },
    SetTagHidden {
        tag: Arc<str>,
        hidden: bool,
    },
    SetTileSize(u16),
    SetKlipyKey(Option<String>),
    LoadEmbed(crate::PreviewLink),
    ClearRecent,
    DeleteAll,
    Send {
        gif: Gif,
        query: String,
        thread_id: Option<Arc<str>>,
    },
    Klipy {
        id: u64,
        query: String,
        page: u32,
        per_page: u32,
    },
    KlipyCategories,
    KlipySuggestions {
        id: u64,
        query: String,
    },
    LoadPreview(Arc<str>),
    Import(PathBuf),
}

#[derive(Debug)]
pub enum GifEvent {
    Library(Arc<GifLibrary>),
    Klipy {
        id: u64,
        page: u32,
        result: Result<KlipyPage, GifError>,
    },
    Categories(Vec<KlipyCategory>),
    Suggestions {
        id: u64,
        suggestions: Vec<Arc<str>>,
    },
    Preview {
        src: Arc<str>,
        bytes: Option<Arc<[u8]>>,
    },
    Embed {
        link: crate::PreviewLink,
        embed: Option<Embed>,
    },
    ImportProgress {
        done: usize,
        total: usize,
    },
    Imported(Result<ImportReport, GifError>),
}

#[derive(Clone, Debug)]
pub enum GifError {
    MissingKlipyKey,
    Klipy(String),
    Import(String),
}

impl fmt::Display for GifError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingKlipyKey => write!(formatter, "Add a Klipy API key to use Klipy search."),
            Self::Klipy(error) => write!(formatter, "Couldn't load GIFs from Klipy: {error}"),
            Self::Import(error) => write!(formatter, "Couldn't import this file: {error}"),
        }
    }
}

impl std::error::Error for GifError {}

pub(crate) struct Gifs {
    inbox: UnboundedSender<Message>,
    task: JoinHandle<()>,
    _handler: EventHandlerDropGuard,
}

impl Gifs {
    pub fn start(client: &Client, events: UnboundedSender<Event>) -> Self {
        let (inbox, receiver) = mpsc::unbounded_channel();
        let updates = inbox.clone();
        let handler = client.add_event_handler(move |event: Raw<AnyGlobalAccountDataEvent>| {
            let _ = updates.send(Message::Remote(event));
            async {}
        });
        let actor = Actor::new(client.clone(), events, inbox.clone());
        Self {
            task: kova_platform::task::spawn(actor.run(receiver)),
            _handler: client.event_handler_drop_guard(handler),
            inbox,
        }
    }

    pub fn handle(&self, command: GifCommand, room_id: Option<Arc<str>>) {
        let _ = self.inbox.send(Message::Command { command, room_id });
    }
}

impl Drop for Gifs {
    fn drop(&mut self) {
        self.task.abort();
    }
}
