use std::{
    pin::pin,
    sync::{Arc, Mutex},
};

use futures_util::{StreamExt, future, stream};
use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Room,
    ruma::{
        OwnedEventId,
        events::{StateEventType, room::power_levels::SyncRoomPowerLevelsEvent},
    },
};
use matrix_sdk_ui::timeline::{RoomExt, TimelineFocus};
use tokio::sync::mpsc::{self, UnboundedSender};

use crate::{
    Error, Event, ListChange,
    feed::{Feed, Gate},
    media_previews::{self, Curtain},
    timeline::shows_event,
};

const LOAD_ACTION: &str = "load the pinned messages";
const PIN_ACTION: &str = "pin the message";
const UNPIN_ACTION: &str = "unpin the message";

pub(crate) struct Pins {
    watch: JoinHandle<()>,
    panel: Mutex<Option<Feed>>,
}

impl Pins {
    pub fn watch(room: &Room, room_id: Arc<str>, events: &UnboundedSender<Event>) -> Self {
        Self {
            watch: kova_platform::task::spawn(watch(room.clone(), room_id, events.clone())),
            panel: Mutex::default(),
        }
    }

    pub fn show(
        &self,
        room: &Room,
        room_id: Arc<str>,
        show: bool,
        events: &UnboundedSender<Event>,
    ) {
        let mut panel = self.panel.lock().expect("pins lock is not poisoned");
        *panel = None;
        if show {
            let feed = |gate| forward(room.clone(), room_id, gate, events.clone());
            *panel = Some(Feed::spawn(events, feed));
        }
    }
}

impl Drop for Pins {
    fn drop(&mut self) {
        self.watch.abort();
    }
}

pub(crate) fn pin(
    room: Room,
    event_id: OwnedEventId,
    pinned: bool,
    events: &UnboundedSender<Event>,
) {
    let events = events.clone();
    kova_platform::task::spawn(async move {
        let (result, action) = if pinned {
            (room.pin_event(&event_id).await, PIN_ACTION)
        } else {
            (room.unpin_event(&event_id).await, UNPIN_ACTION)
        };
        if let Err(error) = result {
            let _ = events.send(Event::Failed(Error::matrix(action)(&error)));
        }
    });
}

async fn watch(room: Room, room_id: Arc<str>, events: UnboundedSender<Event>) {
    let own_user = room.own_user_id().to_owned();
    let (changed, mut levels) = mpsc::unbounded_channel();
    let handler = room.add_event_handler(move |_: SyncRoomPowerLevelsEvent| {
        let _ = changed.send(());
        async {}
    });
    let _guard = room.client().event_handler_drop_guard(handler);
    let current = room.pinned_event_ids().unwrap_or_default();
    let mut updates =
        pin!(stream::once(future::ready(current)).chain(room.pinned_event_ids_stream()));
    let mut event_ids = Vec::new();
    let mut last = None;
    loop {
        tokio::select! {
            update = updates.next() => match update {
                Some(update) => event_ids = update,
                None => return,
            },
            _ = levels.recv() => {}
        }
        let can_pin = room.power_levels().await.is_ok_and(|levels| {
            levels.user_can_send_state(&own_user, StateEventType::RoomPinnedEvents)
        });
        let current = Some((event_ids.clone(), can_pin));
        if last == current {
            continue;
        }
        last = current;
        let event = Event::Pins {
            room_id: room_id.clone(),
            event_ids: event_ids
                .iter()
                .map(|event_id| Arc::from(event_id.as_str()))
                .collect(),
            can_pin,
        };
        if events.send(event).is_err() {
            return;
        }
    }
}

async fn forward(room: Room, room_id: Arc<str>, gate: Gate, events: UnboundedSender<Event>) {
    let timeline = match room
        .timeline_builder()
        .with_focus(TimelineFocus::PinnedEvents)
        .event_filter(shows_event)
        .build()
        .await
    {
        Ok(timeline) => timeline,
        Err(error) => {
            let _ = events.send(Event::Failed(Error::matrix(LOAD_ACTION)(&error)));
            return;
        }
    };
    let curtain = Curtain::new(&room).await;
    let (mut items, updates) = timeline.subscribe().await;
    let reset = ListChange::Reset(items.iter().map(|item| curtain.item(item)).collect());
    let reset = Event::PinnedTimeline {
        room_id: room_id.clone(),
        changes: vec![reset],
    };
    if !gate.send(reset) {
        return;
    }
    let mut updates = pin!(updates);
    let mut redraws = curtain.changes();
    loop {
        let changes = tokio::select! {
            diffs = updates.next() => match diffs {
                Some(diffs) => diffs
                    .into_iter()
                    .map(|diff| {
                        diff.clone().apply(&mut items);
                        ListChange::from_diff(diff, |item| curtain.item(&item))
                    })
                    .collect(),
                None => return,
            },
            change = media_previews::next_change(&mut redraws) => {
                media_previews::redrawn(&change, &items, |item| curtain.item(item))
            }
        };
        let room_id = room_id.clone();
        if !gate.send(Event::PinnedTimeline { room_id, changes }) {
            return;
        }
    }
}
