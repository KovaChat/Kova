use std::{pin::pin, sync::Arc};

use futures_util::{StreamExt, future::join_all};
use matrix_sdk::{
    Client, RoomState,
    ruma::{OwnedRoomId, RoomId, room::RoomType},
};
use matrix_sdk_ui::{
    eyeball_im::Vector,
    spaces::{SpaceFilter, SpaceRoom, SpaceService, room_list::SpaceRoomListPaginationState},
};
use rustc_hash::{FxHashMap, FxHashSet};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Channel, ChannelKind, Error, Event, PublicRoom, SpaceSummary, avatar, calls, media_previews,
    one_line::{UNNAMED_ROOM, UNNAMED_SPACE, name_or, one_line},
};

const ACTION: &str = "load the rooms of a space";
const CHANNELS_KEY: &str = "dev.kova.channels";
const EMPTY_NAME: &str = "Empty Room";
const TOP_LEVEL: u8 = 0;
const MAX_DEPTH: u8 = 8;

pub(crate) async fn forward(service: Arc<SpaceService>, events: UnboundedSender<Event>) {
    let (mut filters, stream) = service.subscribe_to_space_filters().await;
    if events.send(Event::Spaces(summaries(&filters))).is_err() {
        return;
    }
    let mut stream = pin!(stream);
    while let Some(diffs) = stream.next().await {
        for diff in diffs {
            diff.apply(&mut filters);
        }
        if events.send(Event::Spaces(summaries(&filters))).is_err() {
            return;
        }
    }
}

fn summaries(filters: &Vector<SpaceFilter>) -> Vec<SpaceSummary> {
    let mut summaries: Vec<SpaceSummary> = Vec::new();
    for filter in filters {
        if filter.level == TOP_LEVEL {
            summaries.push(SpaceSummary {
                id: filter.space_room.room_id.as_str().into(),
                name: space_name(&filter.space_room),
                avatar: avatar::media_ref(filter.space_room.avatar_url.as_deref()),
                rooms: Vec::new(),
            });
        }
        if let Some(summary) = summaries.last_mut() {
            add_rooms(&mut summary.rooms, &filter.descendants);
        }
    }
    summaries
}

fn add_rooms(rooms: &mut Vec<Arc<str>>, ids: &[OwnedRoomId]) {
    for id in ids {
        if !rooms.iter().any(|known| **known == *id.as_str()) {
            rooms.push(id.as_str().into());
        }
    }
}

pub(crate) async fn send_channels(
    client: Client,
    service: Arc<SpaceService>,
    space_id: Arc<str>,
    events: UnboundedSender<Event>,
) {
    let parsed = match RoomId::parse(&*space_id) {
        Ok(parsed) => parsed,
        Err(error) => {
            let _ = events.send(Event::Failed(Error::matrix(ACTION)(&error)));
            return;
        }
    };
    let key = format!("{CHANNELS_KEY}/{space_id}").into_bytes();
    let store = client.state_store();
    let known: Option<Vec<Channel>> = store
        .get_custom_value(&key)
        .await
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    if let Some(channels) = known.clone() {
        let space_id = space_id.clone();
        let _ = events.send(Event::Channels { space_id, channels });
    }
    let channels: Vec<Channel> = match tree(&service, parsed).await {
        Ok(branches) => branches.iter().map(channel).collect(),
        Err(error) => {
            let _ = events.send(Event::Failed(error));
            return;
        }
    };
    if known.as_ref() != Some(&channels) {
        if let Ok(bytes) = serde_json::to_vec(&channels) {
            let _ = store.set_custom_value(&key, bytes).await;
        }
        let _ = events.send(Event::Channels { space_id, channels });
    }
}

pub(crate) async fn preview(
    service: &SpaceService,
    space_id: OwnedRoomId,
) -> Result<Vec<PublicRoom>, Error> {
    Ok(tree(service, space_id)
        .await?
        .into_iter()
        .map(|branch| public_room(branch.room, branch.kind))
        .collect())
}

struct Branch {
    room: SpaceRoom,
    kind: ChannelKind,
    parent: OwnedRoomId,
    depth: u8,
}

async fn tree(service: &SpaceService, space_id: OwnedRoomId) -> Result<Vec<Branch>, Error> {
    let top = children(service, space_id.clone()).await?;
    let mut seen = FxHashSet::from_iter([space_id.clone()]);
    let mut level = categories(&top, &mut seen);
    let mut found = FxHashMap::from_iter([(space_id.clone(), top)]);
    for _ in 0..MAX_DEPTH {
        let loaded = join_all(level.iter().map(|id| children(service, id.clone()))).await;
        let mut next = Vec::new();
        for (id, rooms) in level.into_iter().zip(loaded) {
            let rooms = rooms.unwrap_or_default();
            next.extend(categories(&rooms, &mut seen));
            found.insert(id, rooms);
        }
        level = next;
    }
    let mut branches = Vec::new();
    arrange(&space_id, TOP_LEVEL, &mut found, &mut branches);
    Ok(branches)
}

fn categories(rooms: &[SpaceRoom], seen: &mut FxHashSet<OwnedRoomId>) -> Vec<OwnedRoomId> {
    rooms
        .iter()
        .filter(|room| room.room_type == Some(RoomType::Space))
        .filter(|room| seen.insert(room.room_id.clone()))
        .map(|room| room.room_id.clone())
        .collect()
}

fn arrange(
    parent: &OwnedRoomId,
    depth: u8,
    found: &mut FxHashMap<OwnedRoomId, Vec<SpaceRoom>>,
    branches: &mut Vec<Branch>,
) {
    let rooms = found.remove(parent).unwrap_or_default();
    let (categories, rooms): (Vec<SpaceRoom>, Vec<SpaceRoom>) = rooms
        .into_iter()
        .partition(|room| room.room_type == Some(RoomType::Space));
    branches.extend(rooms.into_iter().map(|room| Branch {
        room,
        kind: ChannelKind::Room,
        parent: parent.clone(),
        depth,
    }));
    for room in categories {
        let id = room.room_id.clone();
        if found.contains_key(&id) {
            branches.push(Branch {
                room,
                kind: ChannelKind::Category,
                parent: parent.clone(),
                depth,
            });
            arrange(&id, depth + 1, found, branches);
        }
    }
}

async fn children(service: &SpaceService, space_id: OwnedRoomId) -> Result<Vec<SpaceRoom>, Error> {
    let list = service.space_room_list(space_id).await;
    while list.pagination_state() != (SpaceRoomListPaginationState::Idle { end_reached: true }) {
        list.paginate()
            .await
            .map_err(|error| Error::matrix(ACTION)(&error))?;
    }
    Ok(list.rooms().await)
}

pub(crate) fn space_name(room: &SpaceRoom) -> Arc<str> {
    let unnamed = if room.room_type == Some(RoomType::Space) {
        UNNAMED_SPACE
    } else {
        UNNAMED_ROOM
    };
    if room.name.is_none() && room.display_name == EMPTY_NAME {
        return unnamed.into();
    }
    name_or(&room.display_name, unnamed)
}

fn channel(branch: &Branch) -> Channel {
    let room = &branch.room;
    Channel {
        id: room.room_id.as_str().into(),
        name: space_name(room),
        kind: branch.kind,
        is_voice: calls::is_voice(room.room_type.as_ref()),
        parent: branch.parent.as_str().into(),
        depth: branch.depth,
    }
}

fn public_room(room: SpaceRoom, kind: ChannelKind) -> PublicRoom {
    PublicRoom {
        id: room.room_id.as_str().into(),
        alias: room
            .canonical_alias
            .as_ref()
            .map(|alias| Arc::from(alias.as_str())),
        name: space_name(&room),
        topic: one_line(&room.topic.unwrap_or_default()).into(),
        members: room.num_joined_members,
        avatar: avatar::media_ref(room.avatar_url.as_deref()).filter(|_| {
            room.state == Some(RoomState::Joined)
                || media_previews::shows_picture_of(
                    room.join_rule.as_ref().map(|rule| rule.as_str()),
                )
        }),
        is_space: kind == ChannelKind::Category,
    }
}
