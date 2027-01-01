use std::{pin::pin, sync::Arc};

use futures_util::future;
use matrix_sdk::{Room, ruma::OwnedEventId};
use matrix_sdk_ui::timeline::{RoomExt, Timeline, TimelineFocus, TimelineReadReceiptTracking};
use tokio::sync::{Notify, mpsc::UnboundedSender, watch};

use crate::{
    Error, Event, ListChange, Reading, TimelineItem,
    albums::{self, Albums},
    feed::{Feed, Gate},
    media_previews::Curtain,
    steady::{self, Sent},
    timeline,
};

use super::{ThreadEvent, ThreadTimeline};

const HISTORY_PAGE_EVENTS: u16 = 50;
const OPEN_ACTION: &str = "open the thread";

pub(super) struct OpenThread {
    pub root_id: Arc<str>,
    pub timeline: ThreadTimeline,
    pub again: Arc<Notify>,
    _feed: Feed,
}

impl OpenThread {
    pub fn open(
        room: &Room,
        root_id: Arc<str>,
        reading: watch::Receiver<Reading>,
        events: &UnboundedSender<Event>,
    ) -> Option<Self> {
        let thread_id = match OwnedEventId::try_from(&*root_id) {
            Ok(thread_id) => thread_id,
            Err(error) => {
                let _ = events.send(Event::Failed(Error::matrix(OPEN_ACTION)(&error)));
                return None;
            }
        };
        let (sender, timeline) = watch::channel(None);
        let again = Arc::new(Notify::new());
        let feed = Feed::spawn(events, |gate| {
            run(
                room.clone(),
                thread_id,
                root_id.clone(),
                sender,
                (reading, again.clone()),
                (gate, events.clone()),
            )
        });
        Some(Self {
            root_id,
            timeline,
            again,
            _feed: feed,
        })
    }

    pub fn load_older(&self, events: &UnboundedSender<Event>) {
        kova_platform::task::spawn(load_older(
            self.timeline.clone(),
            self.root_id.clone(),
            events.clone(),
        ));
    }
}

pub(super) async fn ready(mut timeline: ThreadTimeline) -> Option<Arc<Timeline>> {
    timeline.wait_for(Option::is_some).await.ok()?.clone()
}

async fn run(
    room: Room,
    thread_id: OwnedEventId,
    root_id: Arc<str>,
    sender: watch::Sender<Option<Arc<Timeline>>>,
    (reading, again): (watch::Receiver<Reading>, Arc<Notify>),
    (gate, events): (Gate, UnboundedSender<Event>),
) {
    let built = room
        .timeline_builder()
        .with_focus(TimelineFocus::Thread { thread_id })
        .event_filter(timeline::shows_event)
        .track_read_marker_and_receipts(TimelineReadReceiptTracking::MessageLikeEvents)
        .build()
        .await;
    let timeline = match built {
        Ok(timeline) => Arc::new(timeline),
        Err(error) => {
            let _ = events.send(Event::Failed(Error::matrix(OPEN_ACTION)(&error)));
            return;
        }
    };
    let curtain = Curtain::new(&room).await;
    albums::recall(&room).await;
    let (initial, stream) = timeline.subscribe().await;
    let mut items: Vec<TimelineItem> = initial.iter().map(|item| curtain.item(item)).collect();
    let albums = Albums::arrange(&mut items);
    let shown = (steady::places(&items), albums, None);
    if !send(&gate, &root_id, vec![ListChange::Reset(items)]) {
        return;
    }
    sender.send_replace(Some(timeline.clone()));
    let read = Notify::new();
    let loaded = load_older(sender.subscribe(), root_id.clone(), events.clone());
    read.notify_one();
    let diffs = future::join(
        loaded,
        steady::forward(
            &timeline,
            curtain,
            (initial, stream),
            (&read, &again),
            shown,
            |Sent { changes, shortened }| {
                let sent = send(&gate, &root_id, changes);
                if shortened {
                    gate.send(Event::Thread(ThreadEvent::HistoryLoaded {
                        root_id: root_id.clone(),
                        reached_start: false,
                    }));
                }
                sent
            },
        ),
    );
    let receipts = timeline::send_receipts(&timeline, &read, reading);
    future::select(pin!(receipts), pin!(diffs)).await;
}

async fn load_older(timeline: ThreadTimeline, root_id: Arc<str>, events: UnboundedSender<Event>) {
    let Some(timeline) = ready(timeline).await else {
        return;
    };
    let reached_start = match timeline.paginate_backwards(HISTORY_PAGE_EVENTS).await {
        Ok(reached_start) => reached_start,
        Err(error) => {
            let _ = events.send(Event::Failed(Error::matrix("load older replies")(&error)));
            false
        }
    };
    let _ = events.send(Event::Thread(ThreadEvent::HistoryLoaded {
        root_id,
        reached_start,
    }));
}

fn send(gate: &Gate, root_id: &Arc<str>, changes: Vec<ListChange<TimelineItem>>) -> bool {
    gate.send(Event::Thread(ThreadEvent::Timeline {
        root_id: root_id.clone(),
        changes,
    }))
}
