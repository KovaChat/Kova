use std::{pin::pin, sync::Arc};

use futures_util::{Stream, StreamExt, stream};
use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room, RoomState,
    deserialized_responses::TimelineEvent,
    ruma::{
        OwnedEventId, OwnedRoomId,
        events::{
            AnySyncEphemeralRoomEvent,
            receipt::{ReceiptEventContent, ReceiptThread, ReceiptType},
        },
        serde::Raw,
    },
    sync::{JoinedRoomUpdate, RoomUpdates},
};
use matrix_sdk_ui::sync_service::State;
use rustc_hash::FxHashSet;
use tokio::{
    sync::broadcast::error::RecvError,
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
};

use super::{
    InboxChange, InboxEntry, InboxPage, InboxRequest,
    listed::{Listed, ReadPart},
    reader::{Message, Reader, edited, fetch},
};
use crate::{Error, Event};

const PAGE_SIZE: u32 = 30;
const SCAN_SIZE: u32 = 100;
const MOST_SCANS: u32 = 10;
const MOST_MISSED_SCANS: u32 = 3;
const MOST_LOCKED: usize = 200;
const RECEIPT_TYPE: &str = "m.receipt";
const REDACTION_TYPE: &str = "m.room.redaction";

pub(crate) struct Inbox {
    id: u64,
    pages: UnboundedSender<Arc<str>>,
    task: JoinHandle<()>,
}

impl Inbox {
    pub fn open(
        client: Client,
        states: impl Stream<Item = State> + matrix_sdk::SendOutsideWasm + 'static,
        request: InboxRequest,
        events: UnboundedSender<Event>,
    ) -> Self {
        let (pages, wanted) = mpsc::unbounded_channel();
        let id = request.id;
        let live = Live {
            client,
            id,
            mentions_only: request.mentions_only,
            events,
            listed: Listed::default(),
            locked: Vec::new(),
            fetched: FxHashSet::default(),
            wanted,
            loaded: false,
            behind: false,
        };
        Self {
            id,
            pages,
            task: kova_platform::task::spawn(live.run(request.from, states)),
        }
    }

    pub fn continues(&self, request: &InboxRequest) -> bool {
        self.id == request.id
            && request
                .from
                .clone()
                .is_some_and(|from| self.pages.send(from).is_ok())
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Live {
    client: Client,
    id: u64,
    mentions_only: bool,
    events: UnboundedSender<Event>,
    listed: Listed,
    locked: Vec<Message>,
    fetched: FxHashSet<OwnedEventId>,
    wanted: UnboundedReceiver<Arc<str>>,
    loaded: bool,
    behind: bool,
}

impl Live {
    async fn run(mut self, from: Option<Arc<str>>, states: impl Stream<Item = State>) {
        let mut updates = self.client.subscribe_to_all_room_updates();
        let mut keys = match self.client.encryption().room_keys_received_stream().await {
            Some(keys) => keys.left_stream(),
            None => stream::pending().right_stream(),
        };
        let mut states = pin!(states);
        self.open_page(from).await;
        let mut running = true;
        loop {
            let changes = tokio::select! {
                from = self.wanted.recv() => match from {
                    Some(from) => {
                        self.open_page(Some(from)).await;
                        continue;
                    }
                    None => return,
                },
                update = updates.recv() => match update {
                    Ok(update) => self.synced(update).await,
                    Err(RecvError::Lagged(_)) => {
                        self.behind = true;
                        Vec::new()
                    }
                    Err(RecvError::Closed) => return,
                },
                Some(keys) = keys.next() => {
                    let rooms = keys.ok().map(|keys| {
                        keys.into_iter().map(|key| key.room_id).collect::<FxHashSet<_>>()
                    });
                    self.unlock(rooms.as_ref()).await
                }
                Some(state) = states.next() => {
                    let resumed = !running;
                    running = matches!(state, State::Running);
                    if running && !self.loaded {
                        self.open_page(None).await;
                    } else {
                        self.behind |= running && resumed;
                    }
                    Vec::new()
                }
            };
            let missed = if self.behind && self.loaded && running {
                self.catch_up().await
            } else {
                Vec::new()
            };
            let changes: Vec<InboxChange> = changes.into_iter().chain(missed).collect();
            if !changes.is_empty() {
                let _ = self.events.send(Event::InboxChanged {
                    id: self.id,
                    changes,
                });
            }
        }
    }

    async fn open_page(&mut self, from: Option<Arc<str>>) {
        let page = self.load(from).await;
        self.loaded |= page.is_ok();
        let _ = self.events.send(Event::Inbox { id: self.id, page });
    }

    // Homeservers only know mentions in messages they can read and that a rule marked
    // when they arrived, so the mentions are picked out of all notifications here.
    async fn load(&mut self, from: Option<Arc<str>>) -> Result<InboxPage, Error> {
        let mut reader = Reader::new(&self.client, self.mentions_only).await;
        let limit = if self.mentions_only {
            SCAN_SIZE
        } else {
            PAGE_SIZE
        };
        let mut entries = Vec::new();
        let mut from = from.as_deref().map(str::to_owned);
        for _ in 0..MOST_SCANS {
            let response = fetch(&self.client, from.take(), limit).await?;
            let empty = response.notifications.is_empty();
            let mut messages = Vec::new();
            for notification in response.notifications {
                messages.extend(Message::notified(&self.client, notification));
            }
            entries.extend(self.read(&mut reader, messages).await);
            from = response.next_token.filter(|_| !empty);
            if from.is_none() || !self.mentions_only || entries.len() >= PAGE_SIZE as usize {
                break;
            }
        }
        self.listed.more = from.is_some();
        Ok(InboxPage {
            entries: self.listed.append(entries),
            next: from.map(Arc::from),
        })
    }

    async fn read(&mut self, reader: &mut Reader, mut messages: Vec<Message>) -> Vec<InboxEntry> {
        for message in &mut messages {
            self.fetched.insert(message.event_id.clone());
            if message.is_encrypted() {
                message.unlock().await;
            }
        }
        let entries = reader.read(&messages).await;
        for message in messages.into_iter().filter(Message::is_encrypted) {
            self.lock(message);
        }
        entries
    }

    fn lock(&mut self, message: Message) {
        if self.locked.len() < MOST_LOCKED
            && !self
                .locked
                .iter()
                .any(|locked| locked.event_id == message.event_id)
        {
            self.locked.push(message);
        }
    }

    async fn synced(&mut self, update: RoomUpdates) -> Vec<InboxChange> {
        let mut changes = Vec::new();
        if !self.loaded {
            return changes;
        }
        let mut new = Vec::new();
        for (room_id, joined) in update.joined {
            let Some(room) = self
                .client
                .get_room(&room_id)
                .filter(|room| room.state() == RoomState::Joined)
            else {
                continue;
            };
            let JoinedRoomUpdate {
                timeline,
                ephemeral,
                unread_notifications,
                ..
            } = joined;
            for event in &timeline.events {
                if !self.changed(&room, event, &mut changes).await {
                    new.extend(Message::synced(&room, event));
                }
            }
            self.behind |= timeline.limited
                && (unread_notifications.notification_count > 0
                    || new.iter().any(|message| message.room.room_id() == room_id));
            for event in &ephemeral {
                changes.extend(self.receipts(&room, event).await);
            }
        }
        new.retain(|message| self.listed.get(message.event_id.as_str()).is_none());
        changes.extend(self.arrived(new).await);
        changes
    }

    async fn changed(
        &mut self,
        room: &Room,
        event: &TimelineEvent,
        changes: &mut Vec<InboxChange>,
    ) -> bool {
        if event.raw().get_field::<&str>("type").ok().flatten() == Some(REDACTION_TYPE) {
            if let Some(event_id) = redacted(event) {
                self.locked.retain(|message| message.event_id != event_id);
                if self.listed.remove(event_id.as_str()) {
                    changes.push(InboxChange::Removed(event_id.as_str().into()));
                }
            }
            return true;
        }
        let Some((event_id, _)) = crate::notifications::edited(event.raw()) else {
            return false;
        };
        if self.listed.get(event_id.as_str()).is_some()
            && let Some((_, text)) = edited(room, event).await
        {
            let updated = self
                .listed
                .update(event_id.as_str(), |entry| entry.text = text);
            changes.extend(updated.map(InboxChange::Updated));
        }
        true
    }

    async fn arrived(&mut self, new: Vec<Message>) -> Vec<InboxChange> {
        if new.is_empty() {
            return Vec::new();
        }
        let mut reader = Reader::new(&self.client, self.mentions_only).await;
        let (notified, other): (Vec<_>, Vec<_>) =
            new.into_iter().partition(|message| message.notifies());
        let entries = reader.read(&notified).await;
        for message in notified.into_iter().chain(other) {
            if message.is_encrypted() {
                self.lock(message);
            }
        }
        self.add(entries)
    }

    fn add(&mut self, entries: Vec<InboxEntry>) -> Vec<InboxChange> {
        entries
            .into_iter()
            .filter(|entry| self.listed.add(entry))
            .map(InboxChange::Added)
            .collect()
    }

    async fn unlock(&mut self, rooms: Option<&FxHashSet<OwnedRoomId>>) -> Vec<InboxChange> {
        let (tried, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.locked)
            .into_iter()
            .partition(|message| rooms.is_none_or(|rooms| rooms.contains(message.room.room_id())));
        self.locked = rest;
        let mut changes = Vec::new();
        let mut reader = None;
        for mut message in tried {
            let Some(event) = message.unlock().await else {
                self.locked.push(message);
                continue;
            };
            let event_id = message.event_id.to_string();
            let listed = self.listed.get(&event_id).is_some();
            if !listed && !message.notifies() {
                self.changed(&message.room, &event, &mut changes).await;
                continue;
            }
            let reader = match &mut reader {
                Some(reader) => reader,
                none => none.insert(Reader::new(&self.client, self.mentions_only).await),
            };
            let entry = reader.read(std::slice::from_ref(&message)).await.pop();
            match entry {
                Some(new) if listed => {
                    let updated = self.listed.update(&event_id, |entry| {
                        let read = entry.read;
                        *entry = InboxEntry { read, ..new };
                    });
                    changes.extend(updated.map(InboxChange::Updated));
                }
                Some(new) => changes.extend(self.add(vec![new])),
                None => {
                    if self.listed.remove(&event_id) {
                        changes.push(InboxChange::Removed(event_id.into()));
                    }
                    self.changed(&message.room, &event, &mut changes).await;
                }
            }
        }
        changes
    }

    async fn receipts(
        &mut self,
        room: &Room,
        event: &Raw<AnySyncEphemeralRoomEvent>,
    ) -> Vec<InboxChange> {
        let room_id = room.room_id().as_str();
        if !self.listed.has_unread(room_id)
            || event.get_field::<&str>("type").ok().flatten() != Some(RECEIPT_TYPE)
        {
            return Vec::new();
        }
        let Ok(Some(content)) = event.get_field::<ReceiptEventContent>("content") else {
            return Vec::new();
        };
        let mut changes = Vec::new();
        for (event_id, receipts) in &content.0 {
            for kind in [ReceiptType::Read, ReceiptType::ReadPrivate] {
                let own = receipts
                    .get(&kind)
                    .and_then(|users| users.get(room.own_user_id()));
                let part = match own.map(|receipt| &receipt.thread) {
                    Some(ReceiptThread::Unthreaded) => ReadPart::Everything,
                    Some(ReceiptThread::Main) => ReadPart::Main,
                    Some(ReceiptThread::Thread(root)) => ReadPart::Thread(root.as_str().into()),
                    _ => continue,
                };
                let sent_ms = match self.listed.get(event_id.as_str()) {
                    Some(entry) => Some(entry.timestamp_ms),
                    None => sent_ms(room, event_id).await,
                };
                let read = self.listed.read(room_id, &part, event_id.as_str(), sent_ms);
                changes.extend(read.into_iter().map(InboxChange::Updated));
            }
        }
        changes
    }

    // A sync can leave out messages after a pause or in a burst. The homeserver's own list
    // knows them, so it is read back to the last notification that came from there.
    async fn catch_up(&mut self) -> Vec<InboxChange> {
        let mut messages = Vec::new();
        let mut from = None;
        let mut reached = false;
        for _ in 0..MOST_MISSED_SCANS {
            let Ok(response) = fetch(&self.client, from.take(), SCAN_SIZE).await else {
                return Vec::new();
            };
            let empty = response.notifications.is_empty();
            for notification in response.notifications {
                let Some(message) = Message::notified(&self.client, notification) else {
                    continue;
                };
                reached |= self.fetched.contains(&message.event_id);
                messages.push(message);
            }
            from = response.next_token.filter(|_| !empty);
            reached |= from.is_none();
            if reached {
                break;
            }
        }
        self.behind = false;
        if !reached {
            self.listed = Listed::default();
            self.locked.clear();
            self.fetched.clear();
            while self.wanted.try_recv().is_ok() {}
            return match self.load(None).await {
                Ok(page) => vec![InboxChange::Reset(page)],
                Err(_) => {
                    self.loaded = false;
                    Vec::new()
                }
            };
        }
        let mut changes = Vec::new();
        let mut new = Vec::new();
        for message in messages {
            let event_id = message.event_id.as_str();
            if self.listed.get(event_id).is_none() {
                new.push(message);
            } else if message.read {
                let updated = self.listed.update(event_id, |entry| entry.read = true);
                changes.extend(updated.map(InboxChange::Updated));
            }
        }
        let mut reader = Reader::new(&self.client, self.mentions_only).await;
        let entries = self.read(&mut reader, new).await;
        changes.extend(self.add(entries));
        changes
    }
}

async fn sent_ms(room: &Room, event_id: &matrix_sdk::ruma::EventId) -> Option<u64> {
    let event = room.load_or_fetch_event(event_id, None).await.ok()?;
    Some(event.timestamp()?.get().into())
}

fn redacted(event: &TimelineEvent) -> Option<OwnedEventId> {
    #[derive(serde::Deserialize)]
    struct Content {
        redacts: OwnedEventId,
    }
    let raw = event.raw();
    let content = raw.get_field::<Content>("content").ok().flatten();
    content
        .map(|content| content.redacts)
        .or_else(|| raw.get_field("redacts").ok().flatten())
}
