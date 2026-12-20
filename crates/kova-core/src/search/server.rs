use std::{collections::VecDeque, sync::Arc};

use matrix_sdk::{
    Client,
    ruma::{
        OwnedRoomId, OwnedUserId, UInt,
        api::client::{
            filter::{RoomEventFilter, UrlFilter},
            search::search_events::v3::{Categories, Criteria, EventContext, OrderBy, Request},
        },
    },
};
use rustc_hash::FxHashSet;

use super::{
    PAGE_SIZE, SEARCH_ACTION, SearchRequest,
    message::{Found, RawMessage},
};
use crate::Error;

pub(super) struct ServerPages {
    criteria: Criteria,
    next_batch: Option<String>,
    pub highlights: Vec<Arc<str>>,
    pub found: VecDeque<Found>,
    pub floor_ms: u64,
    pub done: bool,
}

impl ServerPages {
    pub fn new(rooms: Vec<OwnedRoomId>, request: &SearchRequest) -> Self {
        let mut filter = RoomEventFilter::default();
        filter.rooms = Some(rooms);
        filter.limit = Some(UInt::from(PAGE_SIZE as u32));
        if !request.senders.is_empty() {
            filter.senders = Some(
                request
                    .senders
                    .iter()
                    .filter_map(|sender| OwnedUserId::try_from(&**sender).ok())
                    .collect(),
            );
        }
        if request.has_image || request.has_file {
            filter.url_filter = Some(UrlFilter::EventsWithUrl);
        }
        let mut context = EventContext::new();
        context.before_limit = UInt::MIN;
        context.after_limit = UInt::MIN;
        let mut criteria = Criteria::new(request.terms.join(" "));
        criteria.filter = filter;
        criteria.order_by = Some(OrderBy::Recent);
        criteria.event_context = context;
        Self {
            criteria,
            next_batch: None,
            highlights: Vec::new(),
            found: VecDeque::new(),
            floor_ms: u64::MAX,
            done: false,
        }
    }

    pub async fn load(&mut self, client: &Client, request: &SearchRequest) -> Result<(), Error> {
        let mut categories = Categories::new();
        categories.room_events = Some(self.criteria.clone());
        let mut query = Request::new(categories);
        query.next_batch = self.next_batch.take();
        let response = client
            .send(query)
            .await
            .map_err(|error| Error::matrix(SEARCH_ACTION)(&error))?;
        let events = response.search_categories.room_events;
        let mut seen = FxHashSet::default();
        for message in events.results.iter().filter_map(|result| {
            result
                .result
                .as_ref()?
                .deserialize_as_unchecked::<RawMessage>()
                .ok()
        }) {
            self.floor_ms = self.floor_ms.min(message.origin_server_ts);
            let Some(room_id) = message.room_id.as_deref().map(Arc::<str>::from) else {
                continue;
            };
            if let Some(hit) = message.found(&room_id, None, request, false)
                && seen.insert(hit.event_id.clone())
            {
                self.found.push_back(hit);
            }
        }
        self.next_batch = events.next_batch;
        self.done = self.next_batch.is_none()
            || request.after_ms.is_some_and(|after| self.floor_ms < after);
        self.highlights = events.highlights.into_iter().map(Arc::from).collect();
        Ok(())
    }
}
