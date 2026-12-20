mod listed;
mod live;
mod reader;
mod reason;

use std::sync::Arc;

use matrix_sdk::{
    Client, RoomState,
    ruma::{UInt, api::client::push::get_notifications::v3::Request, push::Action},
    serde_helpers::extract_thread_root,
};
use rustc_hash::FxHashMap;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Event, MediaRef, clock, thread_mentions::ThreadMentions};

pub(crate) use live::Inbox;
pub use reason::InboxReason;

const MISSED_LIMIT: u32 = 200;
const LAST_ONLINE_KEY: &[u8] = b"dev.kova.last_online";

#[derive(Debug)]
pub struct InboxRequest {
    pub id: u64,
    pub mentions_only: bool,
    pub from: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InboxEntry {
    pub room_id: Arc<str>,
    pub room_name: Arc<str>,
    pub event_id: Arc<str>,
    pub thread_id: Option<Arc<str>>,
    pub sender_id: Arc<str>,
    pub sender_name: Arc<str>,
    pub sender_avatar: Option<MediaRef>,
    pub text: Arc<str>,
    pub timestamp_ms: u64,
    pub reason: InboxReason,
    pub read: bool,
}

#[derive(Clone, Debug)]
pub struct InboxPage {
    pub entries: Vec<InboxEntry>,
    pub next: Option<Arc<str>>,
}

#[derive(Clone, Debug)]
pub enum InboxChange {
    Added(InboxEntry),
    Updated(InboxEntry),
    Removed(Arc<str>),
    Reset(InboxPage),
}

pub(crate) async fn remember_online(client: &Client) {
    let now = clock::now_ms().to_be_bytes().to_vec();
    let _ = client
        .state_store()
        .set_custom_value(LAST_ONLINE_KEY, now)
        .await;
}

pub(crate) async fn send_missed(
    client: Client,
    mentions: ThreadMentions,
    events: UnboundedSender<Event>,
) {
    let last_online: Option<u64> = client
        .state_store()
        .get_custom_value(LAST_ONLINE_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|bytes| bytes.try_into().ok())
        .map(u64::from_be_bytes);
    let mut request = Request::new();
    request.limit = Some(UInt::from(MISSED_LIMIT));
    let Ok(response) = client.send(request).await else {
        return;
    };
    let mut rooms: FxHashMap<Arc<str>, u32> = FxHashMap::default();
    for notification in &response.notifications {
        let joined = client
            .get_room(&notification.room_id)
            .is_some_and(|room| room.state() == RoomState::Joined);
        if !joined || notification.read {
            continue;
        }
        if notification.actions.iter().any(Action::is_highlight)
            && let Some(root) = extract_thread_root(&notification.event)
            && let Ok(Some(event_id)) = notification.event.get_field("event_id")
        {
            let room_id = notification.room_id.clone();
            mentions.add(room_id, root, event_id, notification.ts);
        }
        if last_online.is_some_and(|last| u64::from(notification.ts.get()) > last) {
            *rooms
                .entry(notification.room_id.as_str().into())
                .or_default() += 1;
        }
    }
    remember_online(&client).await;
    if !rooms.is_empty() {
        let _ = events.send(Event::Missed(rooms.into_iter().collect()));
    }
}
