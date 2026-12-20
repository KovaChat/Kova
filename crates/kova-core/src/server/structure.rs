use std::{cmp::Ordering, collections::VecDeque};

use matrix_sdk::{
    Client, Room, RoomState,
    ruma::{
        MilliSecondsSinceUnixEpoch, OwnedRoomId, OwnedSpaceChildOrder, RoomId, SpaceChildOrder,
        UInt,
        api::client::space::get_hierarchy,
        events::{space::child::SpaceChildEventContent, space_order::SpaceOrderEventContent},
        room::RoomType,
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use rustc_hash::FxHashSet;

use crate::Error;

use super::{Place, category, joined_room, order};

const DIRECT_CHILDREN: u32 = 1;
const MAX_SPACES: usize = 100;

pub(crate) struct Child {
    pub id: OwnedRoomId,
    pub content: SpaceChildEventContent,
    pub is_space: bool,
    timestamp: MilliSecondsSinceUnixEpoch,
}

impl Child {
    pub fn order(&self) -> Option<&str> {
        self.content.order.as_ref().map(|order| order.as_str())
    }
}

pub(crate) async fn children(client: &Client, space: &Room) -> Result<Vec<Child>, Error> {
    let failed = |error: matrix_sdk::HttpError| Error::matrix("read the rooms of a space")(&error);
    let mut events = Vec::new();
    let mut spaces = FxHashSet::default();
    let mut from = None;
    loop {
        let mut request = get_hierarchy::v1::Request::new(space.room_id().to_owned());
        request.max_depth = Some(UInt::from(DIRECT_CHILDREN));
        request.from = from;
        let response = client.send(request).await.map_err(failed)?;
        for room in response.rooms {
            if room.summary.room_type == Some(RoomType::Space) {
                spaces.insert(room.summary.room_id.clone());
            }
            if room.summary.room_id == space.room_id() {
                events = room.children_state;
            }
        }
        from = response.next_batch;
        if from.is_none() {
            break;
        }
    }
    let mut children: Vec<Child> = events
        .into_iter()
        .filter_map(|raw| raw.deserialize().ok())
        .filter(|event| !event.content.via.is_empty())
        .map(|event| Child {
            is_space: spaces.contains(&event.state_key)
                || client
                    .get_room(&event.state_key)
                    .is_some_and(|room| room.is_space()),
            id: event.state_key,
            content: event.content,
            timestamp: event.origin_server_ts,
        })
        .collect();
    children.sort_by(compare);
    Ok(children)
}

fn compare(left: &Child, right: &Child) -> Ordering {
    match (left.order(), right.order()) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
    .then(left.timestamp.cmp(&right.timestamp))
    .then_with(|| left.id.cmp(&right.id))
}

pub(crate) async fn server_rooms(client: &Client, space: &Room) -> Vec<Room> {
    let mut rooms = Vec::new();
    let mut walk = Walk::new(space.clone());
    while let Some(step) = walk.next(client).await {
        let Ok((_, children)) = step else {
            continue;
        };
        rooms.extend(
            children
                .iter()
                .filter_map(|child| client.get_room(&child.id)),
        );
    }
    rooms
}

pub(super) struct Walk {
    waiting: VecDeque<Room>,
    seen: FxHashSet<OwnedRoomId>,
}

impl Walk {
    pub fn new(space: Room) -> Self {
        Self {
            seen: FxHashSet::from_iter([space.room_id().to_owned()]),
            waiting: VecDeque::from([space]),
        }
    }

    pub async fn next(&mut self, client: &Client) -> Option<Result<(Room, Vec<Child>), Error>> {
        let space = self.waiting.pop_front()?;
        let children = match children(client, &space).await {
            Ok(children) => children,
            Err(error) => return Some(Err(error)),
        };
        for child in children.iter().filter(|child| child.is_space) {
            if self.seen.len() < MAX_SPACES
                && let Some(room) = client.get_room(&child.id)
                && room.state() == RoomState::Joined
                && self.seen.insert(child.id.clone())
            {
                self.waiting.push_back(room);
            }
        }
        Some(Ok((space, children)))
    }
}

pub(super) async fn find_parent(
    client: &Client,
    space_id: &str,
    room_id: &RoomId,
    action: &'static str,
) -> Result<(Room, Vec<Child>), Error> {
    let mut walk = Walk::new(joined_room(client, space_id, action)?);
    while let Some(found) = walk.next(client).await {
        let (space, children) = found?;
        if children.iter().any(|child| child.id == room_id) {
            return Ok((space, children));
        }
    }
    Err(Error::text(
        action,
        format!("{room_id} is not in this space"),
    ))
}

fn target(ids: &[&RoomId], from: usize, place: &Place) -> Option<usize> {
    match place {
        Place::Up => from.checked_sub(1),
        Place::Down => (from + 1 < ids.len()).then_some(from + 1),
        Place::At(target) => ids.iter().position(|id| id.as_str() == &**target),
        Place::Into(_) => None,
    }
    .filter(|to| *to != from)
}

pub(super) fn parse_order(key: &str, action: &'static str) -> Result<OwnedSpaceChildOrder, Error> {
    SpaceChildOrder::parse(key).map_err(|error| Error::matrix(action)(&error))
}

pub(crate) async fn move_channel(
    client: &Client,
    space_id: &str,
    room_id: &str,
    place: &Place,
) -> Result<(), Error> {
    let action = "move the room";
    let room_id = RoomId::parse(room_id).map_err(|error| Error::matrix(action)(&error))?;
    let (parent, children) = find_parent(client, space_id, &room_id, action).await?;
    let foreign = match place {
        Place::Into(target) if **target != *parent.room_id() => Some((target, None)),
        Place::At(target) if !children.iter().any(|child| child.id == **target) => {
            Some((target, Some(target)))
        }
        _ => None,
    };
    if let Some((target, before)) = foreign {
        let from = category::Parent {
            room: parent,
            children,
        };
        return category::move_to_parent(client, space_id, &room_id, from, target, before.cloned())
            .await;
    }
    let category = children
        .iter()
        .any(|child| child.id == room_id && child.is_space);
    let siblings: Vec<&Child> = children
        .iter()
        .filter(|child| child.is_space == category)
        .collect();
    let ids: Vec<&RoomId> = siblings.iter().map(|child| &*child.id).collect();
    let from = ids
        .iter()
        .position(|id| *id == room_id)
        .expect("parent holds the channel");
    let Some(to) = target(&ids, from, place) else {
        return Ok(());
    };
    let orders: Vec<Option<&str>> = siblings.iter().map(|child| child.order()).collect();
    for (index, key) in order::reorder(&orders, from, to) {
        let child = siblings[index];
        let mut content = child.content.clone();
        content.order = Some(parse_order(&key, action)?);
        parent
            .send_state_event_for_key(&child.id, content)
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
    }
    Ok(())
}

pub(crate) async fn move_server(
    client: &Client,
    spaces: &SpaceService,
    space_id: &str,
    place: &Place,
) -> Result<(), Error> {
    let action = "move the space";
    let rooms: Vec<Room> = spaces
        .top_level_joined_spaces()
        .await
        .iter()
        .filter_map(|space| client.get_room(&space.room_id))
        .collect();
    let ids: Vec<&RoomId> = rooms.iter().map(|room| room.room_id()).collect();
    let Some(from) = ids.iter().position(|id| id.as_str() == space_id) else {
        return Ok(());
    };
    let Some(to) = target(&ids, from, place) else {
        return Ok(());
    };
    let mut keys = Vec::with_capacity(rooms.len());
    for room in &rooms {
        let key = room
            .account_data_static::<SpaceOrderEventContent>()
            .await
            .ok()
            .flatten()
            .and_then(|raw| raw.deserialize().ok())
            .map(|event| event.content.order.as_str().to_string());
        keys.push(key);
    }
    let orders: Vec<Option<&str>> = keys.iter().map(Option::as_deref).collect();
    for (index, key) in order::reorder(&orders, from, to) {
        rooms[index]
            .set_account_data(SpaceOrderEventContent::new(parse_order(&key, action)?))
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
    }
    Ok(())
}

pub(crate) async fn remove_channel(
    client: &Client,
    spaces: &SpaceService,
    space_id: &str,
    room_id: &str,
    leave: bool,
) -> Result<(), Error> {
    let action = "delete the room";
    let room_id = RoomId::parse(room_id).map_err(|error| Error::matrix(action)(&error))?;
    let (parent, _) = find_parent(client, space_id, &room_id, action).await?;
    spaces
        .remove_child_from_space(room_id.clone(), parent.room_id().to_owned())
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    if leave && let Some(room) = client.get_room(&room_id) {
        room.leave()
            .await
            .map_err(|error| Error::matrix("leave the room")(&error))?;
    }
    Ok(())
}

pub(crate) async fn leave_server(
    spaces: &SpaceService,
    space_id: &str,
    leave_channels: bool,
) -> Result<(), Error> {
    let action = "leave the space";
    let space_id = RoomId::parse(space_id).map_err(|error| Error::matrix(action)(&error))?;
    let handle = spaces
        .leave_space(&space_id)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    handle
        .leave(|room| leave_channels || room.space_room.room_id == space_id)
        .await
        .map_err(|error| Error::matrix(action)(&error))
}
