mod list;
mod summary;
mod view;

use std::sync::{Arc, Mutex};

use matrix_sdk::Room;
use matrix_sdk_ui::timeline::{Timeline, TimelineEventItemId};
use tokio::sync::{mpsc::UnboundedSender, watch};

use crate::{
    Event, ListChange, MapPlace, MediaDetails, MediaRef, Mention, MessageCommand, MessageId,
    PersonalDataChoice, PickedFile, PollCommand, Reading, Sticker, TimelineItem, UploadSource,
    albums, drafts,
    emoji::{PackLoader, stickers},
    message_command,
    outbox::Outbox,
    polls, timeline,
};

pub(crate) use summary::{convert as summary, text as content_text};

use list::ThreadList;
use view::{OpenThread, ready};

#[derive(Debug)]
pub enum ThreadCommand {
    Open(Arc<str>),
    Close,
    LoadOlder,
    Send {
        body: String,
        reply_to: Option<MessageId>,
        mentions: Vec<Mention>,
    },
    SendSticker(Sticker),
    Upload {
        source: UploadSource,
        personal_data: Option<PersonalDataChoice>,
        caption: Option<String>,
        mentions: Vec<Mention>,
        details: Option<MediaDetails>,
    },
    UploadFiles {
        files: Vec<PickedFile>,
        personal_data: Option<PersonalDataChoice>,
    },
    Poll(PollCommand),
    ShareLocation {
        place: MapPlace,
        text: String,
    },
    ShowList(bool),
    LoadMoreThreads,
}

#[derive(Debug)]
pub enum ThreadEvent {
    Timeline {
        root_id: Arc<str>,
        changes: Vec<ListChange<TimelineItem>>,
    },
    HistoryLoaded {
        root_id: Arc<str>,
        reached_start: bool,
    },
    Listed {
        room_id: Arc<str>,
        threads: Vec<ThreadEntry>,
        more: bool,
    },
}

#[derive(Clone, Debug)]
pub struct ThreadSummary {
    pub replies: u32,
    pub latest: Option<ThreadPreview>,
}

#[derive(Clone, Debug)]
pub struct ThreadPreview {
    pub sender_id: Arc<str>,
    pub sender_name: Arc<str>,
    pub sender_avatar: Option<MediaRef>,
    pub text: Arc<str>,
    pub timestamp_ms: u64,
}

#[derive(Clone, Debug)]
pub struct ThreadEntry {
    pub root_id: Arc<str>,
    pub root: ThreadPreview,
    pub replies: u32,
    pub latest: Option<ThreadPreview>,
    pub unread: bool,
}

type ThreadTimeline = tokio::sync::watch::Receiver<Option<Arc<Timeline>>>;

pub(crate) struct Threads {
    outbox: Outbox,
    open: Mutex<Option<OpenThread>>,
    list: Mutex<Option<ThreadList>>,
}

impl Threads {
    pub fn new(outbox: Outbox) -> Self {
        Self {
            outbox,
            open: Mutex::default(),
            list: Mutex::default(),
        }
    }

    pub fn send_again(&self) {
        if let Some(open) = &*self.open.lock().expect("thread lock is not poisoned") {
            open.again.notify_one();
        }
    }

    pub fn handle(
        &self,
        room: &Room,
        room_id: &Arc<str>,
        packs: &PackLoader,
        command: ThreadCommand,
        reading: &watch::Sender<Reading>,
        events: &UnboundedSender<Event>,
    ) {
        match command {
            ThreadCommand::Open(root_id) => {
                let mut open = self.open.lock().expect("thread lock is not poisoned");
                if open.as_ref().is_none_or(|open| open.root_id != root_id) {
                    drafts::load(room.clone(), room_id.clone(), Some(root_id.clone()), events);
                    *open = OpenThread::open(room, root_id, reading.subscribe(), events);
                } else if let Some(open) = &*open {
                    open.again.notify_one();
                }
            }
            ThreadCommand::Close => {
                self.open
                    .lock()
                    .expect("thread lock is not poisoned")
                    .take();
            }
            ThreadCommand::LoadOlder => {
                if let Some(open) = &*self.open.lock().expect("thread lock is not poisoned") {
                    open.load_older(events);
                }
            }
            ThreadCommand::Send {
                body,
                reply_to,
                mentions,
            } => {
                let packs = packs.clone();
                self.run(timeline::SEND_ACTION, events, move |timeline| {
                    timeline::send_message(timeline, packs, body, reply_to, mentions)
                });
            }
            ThreadCommand::SendSticker(sticker) => {
                self.run("send the sticker", events, move |timeline| async move {
                    timeline
                        .send(stickers::content(&sticker).into())
                        .await
                        .map(drop)
                });
            }
            ThreadCommand::Upload {
                source,
                personal_data,
                caption,
                mentions,
                details,
            } => {
                let packs = packs.clone();
                let file = PickedFile { source, details };
                self.run(timeline::UPLOAD_ACTION, events, move |timeline| {
                    timeline::upload(
                        timeline,
                        packs,
                        file,
                        personal_data,
                        caption,
                        mentions,
                        None,
                    )
                });
            }
            ThreadCommand::UploadFiles {
                files,
                personal_data,
            } => {
                let marks = albums::marks(&files);
                for (file, mark) in files.into_iter().zip(marks) {
                    let packs = packs.clone();
                    self.run(timeline::UPLOAD_ACTION, events, move |timeline| {
                        timeline::upload(
                            timeline,
                            packs,
                            file,
                            personal_data,
                            None,
                            Vec::new(),
                            mark,
                        )
                    });
                }
            }
            ThreadCommand::Poll(command) => {
                self.run("create the poll", events, move |timeline| async move {
                    polls::send(&timeline, command).await
                });
            }
            ThreadCommand::ShareLocation { place, text } => {
                let sender = events.clone();
                self.run("share the location", events, move |timeline| async move {
                    let command = MessageCommand::ShareLocation { place, text };
                    message_command::run(timeline, command, &sender).await
                });
            }
            ThreadCommand::ShowList(show) => {
                *self.list.lock().expect("thread list lock is not poisoned") =
                    show.then(|| ThreadList::start(room, room_id.clone(), events));
            }
            ThreadCommand::LoadMoreThreads => {
                if let Some(list) = &*self.list.lock().expect("thread list lock is not poisoned") {
                    list.load_more(events);
                }
            }
        }
    }

    pub fn timeline(&self) -> Option<ThreadTimeline> {
        self.open
            .lock()
            .expect("thread lock is not poisoned")
            .as_ref()
            .map(|open| open.timeline.clone())
    }

    fn run<F, E>(
        &self,
        action: &'static str,
        events: &UnboundedSender<Event>,
        work: impl FnOnce(Arc<Timeline>) -> F + matrix_sdk::SendOutsideWasm + 'static,
    ) where
        F: Future<Output = Result<(), E>> + matrix_sdk::SendOutsideWasm + 'static,
        E: std::error::Error + matrix_sdk::SendOutsideWasm + 'static,
    {
        let Some(pending) = self.timeline() else {
            return;
        };
        self.outbox.push(timeline::report(
            async move {
                match ready(pending).await {
                    Some(timeline) => work(timeline).await,
                    None => Ok(()),
                }
            },
            action,
            events.clone(),
        ));
    }
}

pub(crate) async fn owner(
    main: Arc<Timeline>,
    thread: Option<ThreadTimeline>,
    id: &MessageId,
) -> Arc<Timeline> {
    let (Some(thread), TimelineEventItemId::EventId(event_id)) = (thread, &id.0) else {
        return main;
    };
    match ready(thread).await {
        Some(thread) if thread.item_by_event_id(event_id).await.is_some() => thread,
        _ => main,
    }
}
