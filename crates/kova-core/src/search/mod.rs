mod message;
mod room;
mod server;

use std::sync::Arc;

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room,
    ruma::{OwnedRoomId, RoomId, UserId},
};
use rustc_hash::FxHashMap;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::one_line::member_name;
use crate::{Error, Event, MediaRef, avatar};
use message::Found;
use room::RoomPages;
use server::ServerPages;

const PAGE_SIZE: usize = 20;
const MAX_PAGED_ROOMS: usize = 8;
const MAX_REQUESTS: usize = 10;
const SEARCH_ACTION: &str = "search messages";

type Profile = (Arc<str>, Option<MediaRef>);

#[derive(Clone, Debug, Default)]
pub struct SearchRequest {
    pub id: u64,
    pub terms: Vec<String>,
    pub rooms: Vec<Arc<str>>,
    pub senders: Vec<Arc<str>>,
    pub has_image: bool,
    pub has_file: bool,
    pub has_link: bool,
    pub before_ms: Option<u64>,
    pub after_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub room_id: Arc<str>,
    pub event_id: Arc<str>,
    pub sender_id: Arc<str>,
    pub sender_name: Arc<str>,
    pub sender_avatar: Option<MediaRef>,
    pub timestamp_ms: u64,
    pub text: Arc<str>,
    pub kind: SearchHitKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchHitKind {
    Text,
    Image,
    File,
}

#[derive(Clone, Debug)]
pub struct SearchPage {
    pub hits: Vec<SearchHit>,
    pub more: bool,
    pub highlights: Vec<Arc<str>>,
}

pub(crate) struct Search {
    more: UnboundedSender<()>,
    task: JoinHandle<()>,
}

impl Search {
    pub fn start(client: Client, request: SearchRequest, events: UnboundedSender<Event>) -> Self {
        let (more, requests) = mpsc::unbounded_channel();
        Self {
            more,
            task: kova_platform::task::spawn(run(client, request, requests, events)),
        }
    }

    pub fn more(&self) {
        let _ = self.more.send(());
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run(
    client: Client,
    request: SearchRequest,
    mut requests: UnboundedReceiver<()>,
    events: UnboundedSender<Event>,
) {
    let id = request.id;
    let mut profiles = Profiles::default();
    let mut pages = Pages::new(&client, &request);
    loop {
        let page = pages.next(&client, &request).await;
        let page = match page {
            Ok((found, more, highlights)) => Ok(SearchPage {
                hits: profiles.hits(&client, found).await,
                more,
                highlights,
            }),
            Err(error) => Err(error),
        };
        let more = page.as_ref().is_ok_and(|page| page.more);
        if events.send(Event::Search { id, page }).is_err() || !more {
            return;
        }
        if requests.recv().await.is_none() {
            return;
        }
    }
}

struct Pages {
    server: Option<ServerPages>,
    rooms: Vec<RoomPages>,
}

impl Pages {
    fn new(client: &Client, request: &SearchRequest) -> Self {
        let rooms: Vec<Room> = request
            .rooms
            .iter()
            .filter_map(|room_id| client.get_room(&OwnedRoomId::try_from(&**room_id).ok()?))
            .collect();
        let few = rooms.len() <= MAX_PAGED_ROOMS;
        let (read, searched): (Vec<Room>, Vec<Room>) = rooms
            .into_iter()
            .partition(|room| request.terms.is_empty() || room.encryption_state().is_encrypted());
        let searched: Vec<OwnedRoomId> = searched
            .iter()
            .map(|room| room.room_id().to_owned())
            .collect();
        Self {
            server: (!searched.is_empty()).then(|| ServerPages::new(searched, request)),
            rooms: read
                .into_iter()
                .map(|room| RoomPages::new(room, few))
                .collect(),
        }
    }

    async fn next(
        &mut self,
        client: &Client,
        request: &SearchRequest,
    ) -> Result<(Vec<Found>, bool, Vec<Arc<str>>), Error> {
        let mut page = Vec::with_capacity(PAGE_SIZE);
        let mut requests = 0;
        while requests < MAX_REQUESTS {
            while page.len() < PAGE_SIZE
                && let Some(found) = self.pop_newest()
            {
                page.push(found);
            }
            if page.len() == PAGE_SIZE {
                break;
            }
            match (self.deepest_unread(), &mut self.server) {
                (Some((Some(index), _)), _) => {
                    requests += usize::from(self.rooms[index].load(client, request).await?);
                }
                (Some((None, _)), Some(server)) => {
                    server.load(client, request).await?;
                    requests += 1;
                }
                _ => break,
            }
        }
        let more = self.deepest_unread().is_some()
            || self.rooms.iter().any(|room| !room.found.is_empty())
            || self
                .server
                .as_ref()
                .is_some_and(|server| !server.found.is_empty());
        let highlights = self
            .server
            .as_mut()
            .map(|server| std::mem::take(&mut server.highlights))
            .unwrap_or_default();
        Ok((page, more, highlights))
    }

    fn deepest_unread(&self) -> Option<(Option<usize>, u64)> {
        let server = self
            .server
            .iter()
            .filter(|server| !server.done && server.found.is_empty())
            .map(|server| (None, server.floor_ms));
        let rooms = self
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, room)| !room.done && room.found.is_empty())
            .map(|(index, room)| (Some(index), room.floor_ms));
        server.chain(rooms).max_by_key(|(_, floor_ms)| *floor_ms)
    }

    fn pop_newest(&mut self) -> Option<Found> {
        let floor_ms = self.deepest_unread().map_or(0, |(_, floor_ms)| floor_ms);
        self.server
            .iter_mut()
            .map(|server| &mut server.found)
            .chain(self.rooms.iter_mut().map(|room| &mut room.found))
            .filter(|found| {
                found
                    .front()
                    .is_some_and(|found| found.timestamp_ms >= floor_ms)
            })
            .max_by_key(|found| found.front().map(|found| found.timestamp_ms))?
            .pop_front()
    }
}

#[derive(Default)]
struct Profiles(FxHashMap<(Arc<str>, Arc<str>), Profile>);

impl Profiles {
    async fn hits(&mut self, client: &Client, found: Vec<Found>) -> Vec<SearchHit> {
        let mut hits = Vec::with_capacity(found.len());
        for found in found {
            let key = (found.room_id.clone(), found.sender_id.clone());
            if !self.0.contains_key(&key) {
                let profile = profile(client, &found.room_id, &found.sender_id).await;
                self.0.insert(key.clone(), profile);
            }
            let (sender_name, sender_avatar) = self.0[&key].clone();
            hits.push(SearchHit {
                room_id: found.room_id,
                event_id: found.event_id,
                sender_id: found.sender_id,
                sender_name,
                sender_avatar,
                timestamp_ms: found.timestamp_ms,
                text: found.text,
                kind: found.kind,
            });
        }
        hits
    }
}

async fn profile(client: &Client, room_id: &str, sender_id: &Arc<str>) -> Profile {
    let member = match (RoomId::parse(room_id), UserId::parse(&**sender_id)) {
        (Ok(room_id), Ok(user_id)) => match client.get_room(&room_id) {
            Some(room) => room.get_member(&user_id).await.ok().flatten(),
            None => None,
        },
        _ => None,
    };
    member.map_or_else(
        || (sender_id.clone(), None),
        |member| (member_name(&member), avatar::media_ref(member.avatar_url())),
    )
}
