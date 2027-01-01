use std::{sync::Arc, time::Duration};

use matrix_sdk::{Room, ruma::OwnedUserId};
use matrix_sdk_ui::timeline::{Timeline, TimelineReadReceiptTracking};
use tokio::sync::{Notify, broadcast, mpsc::UnboundedSender, watch};

use crate::{Event, MessageId, members::SyncedMembers, one_line::member_name, privacy};

use super::{OpenRoom, event_id};

const RECEIPT_INTERVAL: Duration = Duration::from_secs(2);
const RECEIPT_TRACKING_MEMBERS: u64 = 1000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Reading {
    #[default]
    Newest,
    Until(MessageId),
    Paused,
}

pub(super) fn receipt_tracking(room: &Room) -> TimelineReadReceiptTracking {
    if room.joined_members_count() <= RECEIPT_TRACKING_MEMBERS {
        TimelineReadReceiptTracking::MessageLikeEvents
    } else {
        TimelineReadReceiptTracking::Disabled
    }
}

pub(crate) async fn send_receipts(
    timeline: &Timeline,
    read: &Notify,
    mut reading: watch::Receiver<Reading>,
) {
    let threaded = timeline.is_threaded();
    loop {
        let mut current = reading.borrow_and_update().clone();
        if threaded && current != Reading::Paused {
            current = Reading::Newest;
        }
        let read_until = match current.clone() {
            Reading::Newest => timeline.latest_event_id().await,
            Reading::Until(id) => event_id(id),
            Reading::Paused => None,
        };
        if let Some(event_id) = read_until {
            if !threaded {
                let _ = timeline
                    .send_multiple_receipts(privacy::receipts(event_id))
                    .await;
            } else {
                let kind = privacy::receipt_type();
                let _ = timeline.send_single_receipt(kind, event_id).await;
            }
        }
        if !threaded && current != Reading::Paused && timeline.room().is_marked_unread() {
            let _ = timeline.room().set_unread_flag(false).await;
        }
        if current == Reading::Newest {
            tokio::select! {
                () = read.notified() => {}
                _ = reading.changed() => {}
            }
        } else if reading.changed().await.is_err() {
            return;
        }
        kova_platform::time::sleep(RECEIPT_INTERVAL).await;
    }
}

pub(super) async fn forward_typing(
    room: Room,
    room_id: Arc<str>,
    mut typing: broadcast::Receiver<Vec<OwnedUserId>>,
    events: UnboundedSender<Event>,
) {
    let own_user = room.own_user_id().to_owned();
    loop {
        let user_ids = match typing.recv().await {
            Ok(user_ids) => user_ids,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        let mut users = Vec::with_capacity(user_ids.len());
        for user_id in user_ids.iter().filter(|user_id| **user_id != own_user) {
            let name = match room.get_member_no_sync(user_id).await {
                Ok(Some(member)) => member_name(&member),
                _ => Arc::from(user_id.as_str()),
            };
            users.push((Arc::from(user_id.as_str()), name));
        }
        let room_id = room_id.clone();
        if events.send(Event::Typing { room_id, users }).is_err() {
            return;
        }
    }
}

pub(super) async fn fetch_members_once(timeline: &Timeline, synced_members: &SyncedMembers) {
    let room = timeline.room();
    if synced_members.contains(room) {
        return;
    }
    timeline.fetch_members().await;
    if room.are_members_synced() {
        synced_members.insert(room);
    }
}

impl OpenRoom {
    pub fn set_reading(&self, reading: Reading) {
        self.reading.send_if_modified(|current| {
            let changed = *current != reading;
            *current = reading;
            changed
        });
    }

    pub fn typing(&self, typing: bool) {
        if typing && !privacy::typing() {
            return;
        }
        let timeline = self.timeline.clone();
        kova_platform::task::spawn(async move {
            let _ = timeline.room().typing_notice(typing).await;
        });
    }
}
