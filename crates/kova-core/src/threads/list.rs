use std::{pin::pin, sync::Arc};

use futures_util::{StreamExt, stream};
use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Room,
    ruma::{
        MilliSecondsSinceUnixEpoch, OwnedEventId,
        events::receipt::{ReceiptThread, ReceiptType},
    },
};
use matrix_sdk_ui::timeline::{
    ThreadListPaginationState, ThreadListService, thread_list_service::ThreadListItem,
};
use rustc_hash::FxHashMap;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, revisions};

use super::{ThreadEntry, ThreadEvent, summary::preview};

const LOAD_ACTION: &str = "load the threads";

type Stamps = FxHashMap<OwnedEventId, u64>;

pub(super) struct ThreadList {
    service: Arc<ThreadListService>,
    task: JoinHandle<()>,
}

impl ThreadList {
    pub fn start(room: &Room, room_id: Arc<str>, events: &UnboundedSender<Event>) -> Self {
        let service = Arc::new(ThreadListService::new(room.clone()));
        let task = kova_platform::task::spawn(forward(
            room.clone(),
            room_id,
            service.clone(),
            events.clone(),
        ));
        Self { service, task }
    }

    pub fn load_more(&self, events: &UnboundedSender<Event>) {
        kova_platform::task::spawn(paginate(self.service.clone(), events.clone()));
    }
}

impl Drop for ThreadList {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn paginate(service: Arc<ThreadListService>, events: UnboundedSender<Event>) {
    if let Err(error) = service.paginate().await {
        let _ = events.send(Event::Failed(Error::matrix(LOAD_ACTION)(&error)));
    }
}

async fn forward(
    room: Room,
    room_id: Arc<str>,
    service: Arc<ThreadListService>,
    events: UnboundedSender<Event>,
) {
    let (_, items) = service.subscribe_to_items_updates();
    let states = service.subscribe_to_pagination_state_updates();
    let mut changes = pin!(stream::select(
        items.map(drop),
        states
            .filter(|state| {
                std::future::ready(matches!(state, ThreadListPaginationState::Idle { .. }))
            })
            .map(drop),
    ));
    kova_platform::task::spawn(paginate(service.clone(), events.clone()));
    let mut stamps = Stamps::default();
    while changes.next().await.is_some() {
        let mut threads = Vec::new();
        for item in service.items() {
            threads.push(entry(&room, item, &mut stamps).await);
        }
        sort(&mut threads);
        let more = !matches!(
            service.pagination_state(),
            ThreadListPaginationState::Idle { end_reached: true }
        );
        let list = ThreadEvent::Listed {
            room_id: room_id.clone(),
            threads,
            more,
        };
        if events.send(Event::Thread(list)).is_err() {
            return;
        }
    }
}

async fn entry(room: &Room, item: ThreadListItem, stamps: &mut Stamps) -> ThreadEntry {
    let root = &item.root_event;
    let latest_is_own = item
        .latest_event
        .as_ref()
        .is_some_and(|latest| latest.is_own);
    let latest_sent = match &item.latest_event {
        Some(latest) => sent_at(room, &latest.event_id, stamps).await,
        None => 0,
    };
    let unread = !latest_is_own && latest_sent > read_until(room, &root.event_id, stamps).await;
    let mut first = preview(
        &root.sender,
        &root.sender_profile,
        root.content.as_ref(),
        root.timestamp.get().into(),
    );
    if let Some(edited) = revisions::latest(room, &root.event_id).await {
        first.text = edited.latest;
    }
    ThreadEntry {
        root_id: root.event_id.as_str().into(),
        root: first,
        replies: item.num_replies,
        latest: item.latest_event.as_ref().map(|latest| {
            preview(
                &latest.sender,
                &latest.sender_profile,
                latest.content.as_ref(),
                latest_sent,
            )
        }),
        unread,
    }
}

async fn sent_at(room: &Room, event_id: &OwnedEventId, stamps: &mut Stamps) -> u64 {
    if let Some(stamp) = stamps.get(event_id) {
        return *stamp;
    }
    let stamp = room
        .load_or_fetch_event(event_id, None)
        .await
        .ok()
        .and_then(|event| {
            event
                .raw()
                .get_field::<MilliSecondsSinceUnixEpoch>("origin_server_ts")
                .ok()
                .flatten()
        })
        .map_or(0, |stamp| stamp.get().into());
    stamps.insert(event_id.clone(), stamp);
    stamp
}

async fn read_until(room: &Room, root: &OwnedEventId, stamps: &mut Stamps) -> u64 {
    let mut until = 0;
    for thread in [
        ReceiptThread::Thread(root.clone()),
        ReceiptThread::Unthreaded,
    ] {
        for kind in [ReceiptType::Read, ReceiptType::ReadPrivate] {
            let receipt = room
                .load_user_receipt(kind, &thread, room.own_user_id())
                .await;
            if let Ok(Some((event_id, _))) = receipt {
                until = until.max(sent_at(room, &event_id, stamps).await);
            }
        }
    }
    until
}

fn sort(threads: &mut [ThreadEntry]) {
    threads.sort_by_key(|thread| {
        std::cmp::Reverse(
            thread
                .latest
                .as_ref()
                .map_or(thread.root.timestamp_ms, |latest| latest.timestamp_ms),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ThreadPreview;

    fn post(timestamp_ms: u64) -> ThreadPreview {
        ThreadPreview {
            sender_id: "@alice:localhost".into(),
            sender_name: "alice".into(),
            sender_avatar: None,
            text: "hi".into(),
            timestamp_ms,
        }
    }

    fn thread(id: &str, root_ms: u64, latest_ms: Option<u64>) -> ThreadEntry {
        ThreadEntry {
            root_id: id.into(),
            root: post(root_ms),
            replies: u32::from(latest_ms.is_some()),
            latest: latest_ms.map(post),
            unread: false,
        }
    }

    #[test]
    fn threads_sort_by_newest_activity_first() {
        let mut threads = vec![
            thread("$old", 10, Some(20)),
            thread("$busy", 5, Some(90)),
            thread("$quiet", 50, None),
        ];
        sort(&mut threads);
        let order: Vec<&str> = threads.iter().map(|thread| &*thread.root_id).collect();
        assert_eq!(order, ["$busy", "$quiet", "$old"]);
    }
}
