use std::{collections::VecDeque, sync::Arc};

use matrix_sdk::{
    Client, Room,
    cross_process_lock::MappedCrossProcessLockState,
    deserialized_responses::TimelineEvent,
    linked_chunk::{ChunkContent, ChunkIdentifier, LinkedChunkId},
    room::MessagesOptions,
    ruma::{
        MilliSecondsSinceUnixEpoch, OwnedUserId, UInt,
        api::{
            Direction,
            client::{
                filter::{RoomEventFilter, UrlFilter},
                room::get_event_by_timestamp,
            },
        },
    },
};
use rustc_hash::FxHashMap;

use super::{
    SEARCH_ACTION, SearchRequest,
    message::{Body, Found, RawMessage},
};
use crate::Error;

const PAGE_EVENTS: u32 = 100;
const MESSAGE_TYPES: [&str; 2] = ["m.room.message", "m.room.encrypted"];

enum Source {
    Store { before: Option<ChunkIdentifier> },
    Homeserver { from: Option<String> },
}

pub(super) struct RoomPages {
    room: Room,
    room_id: Arc<str>,
    source: Source,
    edits: FxHashMap<(String, String), Body>,
    started: bool,
    pub found: VecDeque<Found>,
    pub floor_ms: u64,
    pub done: bool,
}

impl RoomPages {
    pub fn new(room: Room, from_homeserver: bool) -> Self {
        Self {
            room_id: room.room_id().as_str().into(),
            room,
            source: if from_homeserver {
                Source::Homeserver { from: None }
            } else {
                Source::Store { before: None }
            },
            edits: FxHashMap::default(),
            started: false,
            found: VecDeque::new(),
            floor_ms: u64::MAX,
            done: false,
        }
    }

    pub async fn load(&mut self, client: &Client, request: &SearchRequest) -> Result<bool, Error> {
        let events = match &self.source {
            Source::Store { .. } => self.load_chunk(client).await?,
            Source::Homeserver { .. } => self.load_messages(client, request).await?,
        };
        self.started = true;
        for event in &events {
            let Ok(message) = event.raw().deserialize_as_unchecked::<RawMessage>() else {
                continue;
            };
            self.floor_ms = self.floor_ms.min(message.origin_server_ts);
            self.read(message, request);
        }
        if request.after_ms.is_some_and(|after| self.floor_ms < after) {
            self.done = true;
        }
        Ok(matches!(self.source, Source::Homeserver { .. }))
    }

    fn read(&mut self, message: RawMessage, request: &SearchRequest) {
        if let Some(original) = message.replaces().map(str::to_owned) {
            let author = message.sender.clone();
            if let Some(body) = message.into_replacement() {
                self.edits.entry((original, author)).or_insert(body);
            }
            return;
        }
        let edited = self
            .edits
            .remove(&(message.event_id.clone(), message.sender.clone()));
        self.found
            .extend(message.found(&self.room_id, edited.as_ref(), request, true));
    }

    async fn load_chunk(&mut self, client: &Client) -> Result<Vec<TimelineEvent>, Error> {
        let failed =
            |error: &(dyn std::error::Error + 'static)| Error::matrix(SEARCH_ACTION)(error);
        let store = match client
            .event_cache_store()
            .lock()
            .await
            .map_err(|error| failed(&error))?
        {
            MappedCrossProcessLockState::Clean(store)
            | MappedCrossProcessLockState::Dirty(store) => store,
        };
        let id = LinkedChunkId::Room(self.room.room_id());
        let chunk = match self.source {
            Source::Store {
                before: Some(before),
            } => store
                .load_previous_chunk(id, before)
                .await
                .map_err(|error| failed(&error))?,
            _ => {
                store
                    .load_last_chunk(id)
                    .await
                    .map_err(|error| failed(&error))?
                    .0
            }
        };
        let Some(chunk) = chunk else {
            self.done = true;
            return Ok(Vec::new());
        };
        self.done = chunk.previous.is_none();
        self.source = Source::Store {
            before: Some(chunk.identifier),
        };
        Ok(match chunk.content {
            ChunkContent::Items(mut events) => {
                events.reverse();
                events
            }
            ChunkContent::Gap(_) => Vec::new(),
        })
    }

    async fn load_messages(
        &mut self,
        client: &Client,
        request: &SearchRequest,
    ) -> Result<Vec<TimelineEvent>, Error> {
        if !self.started
            && let Some(before) = request.before_ms
        {
            self.source = Source::Homeserver {
                from: self.token_before(client, before).await,
            };
        }
        let mut options = MessagesOptions::new(Direction::Backward);
        options.limit = UInt::from(PAGE_EVENTS);
        options.filter = filter(request, self.room.encryption_state().is_encrypted());
        if let Source::Homeserver { from } = &self.source {
            options.from = from.clone();
        }
        let page = self
            .room
            .messages(options)
            .await
            .map_err(|error| Error::matrix(SEARCH_ACTION)(&error))?;
        self.done = page.end.is_none();
        self.source = Source::Homeserver { from: page.end };
        Ok(page.chunk)
    }

    async fn token_before(&self, client: &Client, before_ms: u64) -> Option<String> {
        let request = get_event_by_timestamp::v1::Request::new(
            self.room.room_id().to_owned(),
            MilliSecondsSinceUnixEpoch(UInt::new(before_ms)?),
            Direction::Backward,
        );
        let event_id = client.send(request).await.ok()?.event_id;
        self.room
            .event_with_context(&event_id, false, UInt::MIN, None)
            .await
            .ok()?
            .next_batch_token
    }
}

fn filter(request: &SearchRequest, encrypted: bool) -> RoomEventFilter {
    let mut filter = RoomEventFilter::default();
    filter.types = Some(MESSAGE_TYPES.map(str::to_owned).into());
    if !request.senders.is_empty() {
        filter.senders = Some(
            request
                .senders
                .iter()
                .filter_map(|sender| OwnedUserId::try_from(&**sender).ok())
                .collect(),
        );
    }
    if !encrypted && (request.has_image || request.has_file) {
        filter.url_filter = Some(UrlFilter::EventsWithUrl);
    }
    filter
}
