mod edits;
mod reading;
mod sending;

use std::{
    future::Future,
    pin::pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use futures_util::{Stream, future};
use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Room,
    event_handler::EventHandlerDropGuard,
    ruma::{
        EventId, OwnedEventId,
        events::{AnySyncTimelineEvent, StateEventType},
        room_version_rules::RoomVersionRules,
    },
};
use matrix_sdk_ui::{
    eyeball_im::{Vector, VectorDiff},
    timeline::{
        RoomExt, Timeline, TimelineEventFocusThreadMode, TimelineEventItemId, TimelineFocus,
        TimelineItem as SdkTimelineItem, default_event_filter,
    },
};
use tokio::{
    sync::mpsc::UnboundedSender,
    sync::{Notify, oneshot, watch},
};

use crate::{
    Error, Event, ListChange, ListKind, MessageCommand, MessageId, TimelineItem,
    albums::{self, Albums},
    emoji::PackLoader,
    feed::{Feed, Gate},
    gallery,
    media_previews::Curtain,
    members::SyncedMembers,
    message_command,
    outbox::Outbox,
    pins::{self, Pins},
    read_marker, recipients,
    steady::{self, Sent},
    threads::{self, ThreadCommand, Threads},
};

pub(crate) use edits::find;
pub use reading::Reading;
pub(crate) use reading::send_receipts;
use reading::{fetch_members_once, forward_typing, receipt_tracking};
pub(crate) use sending::{send_message, upload};

pub(crate) const SEND_ACTION: &str = "send the message";
pub(crate) const UPLOAD_ACTION: &str = "upload the file";
const HISTORY_PAGE_EVENTS: u16 = 50;
const CONTEXT_EVENTS: u16 = 30;

static SHOWS_ROOM_CHANGES: AtomicBool = AtomicBool::new(true);

pub fn set_shows_room_changes(shows: bool) {
    SHOWS_ROOM_CHANGES.store(shows, Ordering::Relaxed);
}

pub(crate) struct OpenRoom {
    reading: watch::Sender<Reading>,
    pub room_id: Arc<str>,
    pub event_id: Option<Arc<str>>,
    timeline: Arc<Timeline>,
    packs: PackLoader,
    feed: Feed,
    again: Arc<Notify>,
    tasks: [JoinHandle<()>; 2],
    _typing_guard: EventHandlerDropGuard,
    pins: Pins,
    threads: Threads,
    outbox: Outbox,
}

impl OpenRoom {
    pub async fn open(
        room: &Room,
        room_id: Arc<str>,
        event_id: Option<Arc<str>>,
        packs: PackLoader,
        synced_members: SyncedMembers,
        events: &UnboundedSender<Event>,
    ) -> Result<Self, Error> {
        let focus = match event_id.as_deref() {
            Some(event_id) => TimelineFocus::Event {
                target: EventId::parse(event_id)
                    .map_err(|error| Error::matrix("open the message")(&error))?,
                num_context_events: CONTEXT_EVENTS,
                thread_mode: TimelineEventFocusThreadMode::Automatic {
                    hide_threaded_events: true,
                },
            },
            None => TimelineFocus::Live {
                hide_threaded_events: true,
            },
        };
        let timeline = Arc::new(
            room.timeline_builder()
                .with_focus(focus)
                .track_read_marker_and_receipts(receipt_tracking(room))
                .event_filter(shows_event)
                .build()
                .await
                .map_err(|error| Error::matrix("open the room")(&error))?,
        );
        let curtain = Curtain::new(room).await;
        albums::recall(room).await;
        let (initial, stream) = timeline.subscribe().await;
        let _ = events.send(Event::TimelineFocus {
            room_id: room_id.clone(),
            event_id: event_id.clone(),
        });
        let mut items: Vec<TimelineItem> = initial.iter().map(|item| curtain.item(item)).collect();
        let (known, read_until) = oneshot::channel();
        let albums = Albums::arrange(&mut items);
        let shown = (steady::places(&items), albums, Some(read_until));
        let enough = event_id.is_none() && items.len() >= usize::from(HISTORY_PAGE_EVENTS);
        let _ = events.send(Event::Timeline {
            room_id: room_id.clone(),
            changes: vec![ListChange::Reset(items)],
        });
        read_marker::send_unread_start(room, room_id.clone(), known, events).await;
        let pins = Pins::watch(room, room_id.clone(), events);
        let (typing_guard, typing) = room.subscribe_to_typing_notifications();
        let tasks = [
            kova_platform::task::spawn(forward_typing(
                room.clone(),
                room_id.clone(),
                typing,
                events.clone(),
            )),
            kova_platform::task::spawn(recipients::forward_excluded(
                room.clone(),
                room_id.clone(),
                events.clone(),
            )),
        ];
        let reading = watch::Sender::new(if event_id.is_some() {
            Reading::Paused
        } else {
            Reading::Newest
        });
        let again = Arc::new(Notify::new());
        let feed = Feed::spawn(events, |gate| {
            forward(
                timeline.clone(),
                synced_members,
                room_id.clone(),
                (curtain, shown),
                (initial, stream),
                gate,
                (reading.subscribe(), again.clone()),
            )
        });
        if enough {
            feed.gate().send(Event::HistoryLoaded {
                room_id: room_id.clone(),
                reached_start: false,
            });
        } else {
            load_history(timeline.clone(), room_id.clone(), feed.gate());
        }
        let outbox = Outbox::new();
        Ok(Self {
            reading,
            event_id,
            room_id,
            timeline,
            packs,
            feed,
            again,
            tasks,
            _typing_guard: typing_guard,
            pins,
            threads: Threads::new(outbox.clone()),
            outbox,
        })
    }

    pub fn thread(&self, command: ThreadCommand, events: &UnboundedSender<Event>) {
        self.threads.handle(
            self.timeline.room(),
            &self.room_id,
            &self.packs,
            command,
            &self.reading,
            events,
        );
    }

    pub fn send_again(&self, list: ListKind, events: &UnboundedSender<Event>) {
        match list {
            ListKind::Rooms => {}
            ListKind::Messages => self.again.notify_one(),
            ListKind::Thread => self.threads.send_again(),
            ListKind::Pins => self.show_pins(true, events),
        }
    }

    pub fn show_pins(&self, show: bool, events: &UnboundedSender<Event>) {
        self.pins
            .show(self.timeline.room(), self.room_id.clone(), show, events);
    }

    pub fn pin(&self, id: MessageId, pinned: bool, events: &UnboundedSender<Event>) {
        let Some(event_id) = event_id(id) else {
            return;
        };
        pins::pin(self.timeline.room().clone(), event_id, pinned, events);
    }

    pub fn load_newer(&self, events: &UnboundedSender<Event>) {
        let (timeline, events) = (self.timeline.clone(), events.clone());
        let room_id = self.room_id.clone();
        kova_platform::task::spawn(async move {
            let reached_end = match timeline.paginate_forwards(HISTORY_PAGE_EVENTS).await {
                Ok(reached_end) => reached_end,
                Err(error) => {
                    let _ =
                        events.send(Event::Failed(Error::matrix("load newer messages")(&error)));
                    false
                }
            };
            let _ = events.send(Event::NewerLoaded {
                room_id,
                reached_end,
            });
        });
    }

    pub fn load_older(&self) {
        load_history(
            self.timeline.clone(),
            self.room_id.clone(),
            self.feed.gate(),
        );
    }

    pub fn message(&self, command: MessageCommand, events: &UnboundedSender<Event>) {
        let thread = self.threads.timeline();
        let (timeline, events) = (self.timeline.clone(), events.clone());
        kova_platform::task::spawn(async move {
            let timeline = match command.message() {
                Some(id) => threads::owner(timeline, thread, id).await,
                None => timeline,
            };
            if let Err(error) = message_command::run(timeline, command, &events).await {
                let _ = events.send(Event::Failed(error));
            }
        });
    }

    fn spawn<F, E>(
        &self,
        action: &'static str,
        events: &UnboundedSender<Event>,
        work: impl FnOnce(Arc<Timeline>) -> F,
    ) where
        F: Future<Output = Result<(), E>> + matrix_sdk::SendOutsideWasm + 'static,
        E: std::error::Error + 'static,
    {
        spawn(work(self.timeline.clone()), action, events);
    }
}

pub(crate) fn spawn<F, E>(future: F, action: &'static str, events: &UnboundedSender<Event>)
where
    F: Future<Output = Result<(), E>> + matrix_sdk::SendOutsideWasm + 'static,
    E: std::error::Error + 'static,
{
    kova_platform::task::spawn(report(future, action, events.clone()));
}

pub(crate) async fn report<F, E>(future: F, action: &'static str, events: UnboundedSender<Event>)
where
    F: Future<Output = Result<(), E>>,
    E: std::error::Error + 'static,
{
    if let Err(error) = future.await {
        let _ = events.send(Event::Failed(Error::matrix(action)(&error)));
    }
}

impl Drop for OpenRoom {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
    }
}

pub(crate) fn shows_event(event: &AnySyncTimelineEvent, rules: &RoomVersionRules) -> bool {
    shows_kind(event, SHOWS_ROOM_CHANGES.load(Ordering::Relaxed))
        && (gallery::is_new(event) || default_event_filter(event, rules))
}

fn shows_kind(event: &AnySyncTimelineEvent, room_changes: bool) -> bool {
    match event {
        AnySyncTimelineEvent::State(_) if !room_changes => false,
        AnySyncTimelineEvent::State(state) => matches!(
            state.event_type(),
            StateEventType::RoomMember
                | StateEventType::RoomName
                | StateEventType::RoomTopic
                | StateEventType::RoomAvatar
                | StateEventType::RoomEncryption
                | StateEventType::RoomPinnedEvents
                | StateEventType::RoomCreate
                | StateEventType::RoomPowerLevels
                | StateEventType::RoomJoinRules
                | StateEventType::RoomHistoryVisibility
                | StateEventType::RoomCanonicalAlias
                | StateEventType::RoomGuestAccess
                | StateEventType::RoomServerAcl
                | StateEventType::RoomTombstone
        ),
        AnySyncTimelineEvent::MessageLike(_) => true,
    }
}

fn event_id(id: MessageId) -> Option<OwnedEventId> {
    match id.0 {
        TimelineEventItemId::EventId(event_id) => Some(event_id),
        TimelineEventItemId::TransactionId(_) => None,
    }
}

fn load_history(timeline: Arc<Timeline>, room_id: Arc<str>, gate: Gate) {
    kova_platform::task::spawn(async move {
        let reached_start = match timeline.paginate_backwards(HISTORY_PAGE_EVENTS).await {
            Ok(reached_start) => reached_start,
            Err(error) => {
                gate.send(Event::Failed(Error::matrix("load older messages")(&error)));
                false
            }
        };
        gate.send(Event::HistoryLoaded {
            room_id,
            reached_start,
        });
    });
}

async fn forward(
    timeline: Arc<Timeline>,
    synced_members: SyncedMembers,
    room_id: Arc<str>,
    (curtain, shown): (Curtain, steady::Shown),
    updates: (
        Vector<Arc<SdkTimelineItem>>,
        impl Stream<Item = Vec<VectorDiff<Arc<SdkTimelineItem>>>>,
    ),
    gate: Gate,
    (reading, again): (watch::Receiver<Reading>, Arc<Notify>),
) {
    let read = Notify::new();
    let send = |Sent { changes, shortened }| {
        let sent = gate.send(Event::Timeline {
            room_id: room_id.clone(),
            changes,
        });
        if shortened {
            gate.send(Event::HistoryLoaded {
                room_id: room_id.clone(),
                reached_start: false,
            });
        }
        sent
    };
    let diffs = steady::forward(&timeline, curtain, updates, (&read, &again), shown, send);
    let loaded = future::join(fetch_members_once(&timeline, &synced_members), diffs);
    future::select(pin!(send_receipts(&timeline, &read, reading)), pin!(loaded)).await;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn hidden_room_changes_leave_only_messages() {
        let event = |kind: &str, content, state_key: Option<&str>| {
            let mut event = json!({
                "type": kind,
                "event_id": "$1",
                "sender": "@bob:x.org",
                "origin_server_ts": 1,
                "content": content,
            });
            if let Some(state_key) = state_key {
                event["state_key"] = state_key.into();
            }
            serde_json::from_value::<AnySyncTimelineEvent>(event).unwrap()
        };
        let joined = event(
            "m.room.member",
            json!({ "membership": "join" }),
            Some("@bob:x.org"),
        );
        let text = json!({ "msgtype": "m.text", "body": "Hi" });
        let message = event("m.room.message", text, None);
        assert!(shows_kind(&joined, true));
        assert!(!shows_kind(&joined, false));
        assert!(shows_kind(&message, false));
    }
}
