use std::{sync::Arc, time::Duration};

use matrix_sdk::{
    Client, HttpError, Room, RoomState,
    config::RequestConfig,
    deserialized_responses::SyncOrStrippedState,
    ruma::{
        OwnedRoomId, OwnedRoomOrAliasId, OwnedServerName, OwnedUserId, RoomAliasId, RoomId,
        RoomOrAliasId, UInt, UserId,
        api::client::{membership::join_room_by_id_or_alias, space::get_hierarchy},
        assign,
        events::{
            SyncStateEvent, room::tombstone::RoomTombstoneEventContent,
            space::child::SpaceChildEventContent,
        },
    },
};
use tokio::sync::broadcast::error::RecvError;

use crate::{
    Error,
    error::{self, JOIN_ACTION},
    links::parse_address,
    privacy,
    room::knock,
    rooms,
    server::server_rooms,
    thread_mentions::ThreadMentions,
};

const MARK_READ: &str = "mark the room as read";
const JOIN_TIMEOUT: Duration = Duration::from_secs(600);
const JOIN_RETRY_TIME: Duration = Duration::from_secs(180);
const JOIN_RETRIES: u32 = 2;
const JOIN_RETRY_DELAY: Duration = Duration::from_secs(5);
const ASK_AGAIN_DELAY: Duration = Duration::from_secs(5);
const ASK_AGAIN_LIMIT: Duration = Duration::from_secs(60);
const ECHO_TIMEOUT: Duration = Duration::from_secs(60);
const CATEGORY_DEPTH: u32 = 2;

#[derive(Debug)]
pub enum MembershipChange {
    Join(Arc<str>),
    Leave(Arc<str>),
    Knock {
        address: String,
        reason: Option<String>,
    },
    FollowUpgrade(Arc<str>),
    JoinAddress(String),
    StartDirect(String),
    Kick {
        room_id: Arc<str>,
        user_id: Arc<str>,
    },
    Ban {
        room_id: Arc<str>,
        user_id: Arc<str>,
    },
    MarkRead(Vec<Arc<str>>),
    MarkSpaceRead(Arc<str>),
}

impl MembershipChange {
    pub(crate) fn joins(&self) -> Option<&str> {
        match self {
            Self::Join(address) | Self::FollowUpgrade(address) => Some(address),
            Self::JoinAddress(address) => Some(address),
            _ => None,
        }
    }
}

pub(crate) async fn direct_invite(
    client: &Client,
    change: &MembershipChange,
) -> Option<OwnedRoomId> {
    let MembershipChange::Join(room_id) = change else {
        return None;
    };
    let room = client.get_room(&RoomId::parse(&**room_id).ok()?)?;
    let is_direct = room.state() == RoomState::Invited && room.is_direct().await.unwrap_or(false);
    is_direct.then(|| room.room_id().to_owned())
}

pub(crate) async fn apply(
    client: &Client,
    mentions: &ThreadMentions,
    change: MembershipChange,
) -> Result<Option<Arc<str>>, Error> {
    match change {
        MembershipChange::Join(room_id) => {
            let parsed =
                RoomId::parse(&*room_id).map_err(|error| Error::matrix("join the room")(&error))?;
            let via = via_servers(client, &parsed).await;
            join(client, parsed.into(), via).await.map(Some)
        }
        MembershipChange::Leave(room_id) => {
            let parsed = RoomId::parse(&*room_id)
                .map_err(|error| Error::matrix("leave the room")(&error))?;
            let room = client.get_room(&parsed).ok_or_else(|| {
                Error::text("leave the room", format!("{room_id} is not a known room"))
            })?;
            room.leave()
                .await
                .map_err(|error| Error::matrix("leave the room")(&error))?;
            Ok(None)
        }
        MembershipChange::Knock { address, reason } => {
            knock(client, &address, reason).await?;
            Ok(None)
        }
        MembershipChange::FollowUpgrade(room_id) => {
            let (successor, via) = successor(client, &room_id).await?;
            join(client, successor.into(), via).await.map(Some)
        }
        MembershipChange::JoinAddress(address) => {
            let (target, via) = parse_address(&address).ok_or_else(|| {
                Error::text(
                    "join the room",
                    format!("{address} is not a room address or link"),
                )
            })?;
            join(client, target, via).await.map(Some)
        }
        MembershipChange::StartDirect(user) => {
            let parsed = <&UserId>::try_from(user.trim())
                .map_err(|error| Error::matrix("start the conversation")(&error))?;
            let room = match client.get_dm_room(parsed) {
                Some(room) => room,
                None => client
                    .create_dm(parsed)
                    .await
                    .map_err(|error| Error::matrix("start the conversation")(&error))?,
            };
            Ok(Some(room.room_id().as_str().into()))
        }
        MembershipChange::Kick { room_id, user_id } => {
            let (room, user) = room_and_user(client, &room_id, &user_id, "kick the member")?;
            room.kick_user(&user, None)
                .await
                .map_err(|error| Error::matrix("kick the member")(&error))?;
            Ok(None)
        }
        MembershipChange::Ban { room_id, user_id } => {
            let (room, user) = room_and_user(client, &room_id, &user_id, "ban the member")?;
            room.ban_user(&user, None)
                .await
                .map_err(|error| Error::matrix("ban the member")(&error))?;
            Ok(None)
        }
        MembershipChange::MarkRead(room_ids) => {
            for room_id in room_ids {
                let room = known_room(client, &room_id, MARK_READ)?;
                mark_read(&room, mentions).await?;
            }
            Ok(None)
        }
        MembershipChange::MarkSpaceRead(space_id) => {
            let space = known_room(client, &space_id, MARK_READ)?;
            for room in server_rooms(client, &space).await {
                mark_read(&room, mentions).await?;
            }
            Ok(None)
        }
    }
}

fn room_and_user(
    client: &Client,
    room_id: &str,
    user_id: &str,
    action: &'static str,
) -> Result<(Room, OwnedUserId), Error> {
    let room = known_room(client, room_id, action)?;
    let user = UserId::parse(user_id).map_err(|error| Error::matrix(action)(&error))?;
    Ok((room, user))
}

fn known_room(client: &Client, room_id: &str, action: &'static str) -> Result<Room, Error> {
    let parsed = RoomId::parse(room_id).map_err(|error| Error::matrix(action)(&error))?;
    client
        .get_room(&parsed)
        .ok_or_else(|| Error::text(action, format!("{room_id} is not a known room")))
}

async fn mark_read(room: &Room, mentions: &ThreadMentions) -> Result<(), Error> {
    mentions.mark_read(room).await;
    let unread = room.num_unread_messages() > 0
        || room.num_unread_mentions() > 0
        || room.unread_notification_counts().notification_count > 0;
    if unread && let Some(event_id) = room.latest_event().event_id() {
        let receipts = privacy::receipts(event_id);
        room.send_multiple_receipts(receipts)
            .await
            .map_err(|error| Error::matrix(MARK_READ)(&error))?;
    }
    if room.is_marked_unread() {
        room.set_unread_flag(false)
            .await
            .map_err(|error| Error::matrix(MARK_READ)(&error))?;
    }
    Ok(())
}

async fn join(
    client: &Client,
    target: OwnedRoomOrAliasId,
    via: Vec<OwnedServerName>,
) -> Result<Arc<str>, Error> {
    let invited = invited_room(client, &target);
    let direct_invite = match &invited {
        Some(room) => room.is_direct().await.unwrap_or(false),
        None => false,
    };
    if invited.is_some()
        && let Ok(room) = client.join_room_by_id_or_alias(&target, &via).await
    {
        wait_for_echo(client, room.room_id()).await;
        return Ok(room.room_id().as_str().into());
    }
    let room_id = tokio::select! {
        answer = ask_to_join(client, target.clone(), via) => {
            answer.map_err(|error| Error::matrix(JOIN_ACTION)(&error))?
        }
        room_id = arrival(client, &target) => room_id,
    };
    wait_for_echo(client, &room_id).await;
    if direct_invite && let Some(room) = client.get_room(&room_id) {
        let _ = rooms::mark_direct(&room).await;
    }
    Ok(room_id.as_str().into())
}

async fn ask_to_join(
    client: &Client,
    target: OwnedRoomOrAliasId,
    via: Vec<OwnedServerName>,
) -> Result<OwnedRoomId, HttpError> {
    let request = assign!(join_room_by_id_or_alias::v3::Request::new(target), { via });
    let mut attempt = 0;
    let mut pause = ASK_AGAIN_DELAY;
    loop {
        let result = client
            .send(request.clone())
            .with_request_config(
                RequestConfig::default()
                    .timeout(JOIN_TIMEOUT)
                    .max_retry_time(JOIN_RETRY_TIME),
            )
            .await;
        match result {
            Ok(response) => return Ok(response.room_id),
            Err(error) if error::is_undecided(&error) => {
                kova_platform::time::sleep(pause).await;
                pause = (pause * 2).min(ASK_AGAIN_LIMIT);
            }
            Err(error) if attempt < JOIN_RETRIES && error::is_server_fault(&error) => {
                attempt += 1;
                kova_platform::time::sleep(JOIN_RETRY_DELAY * attempt).await;
            }
            Err(error) => return Err(error),
        }
    }
}

async fn arrival(client: &Client, target: &RoomOrAliasId) -> OwnedRoomId {
    let room_id = match <&RoomAliasId>::try_from(target) {
        Ok(alias) => match client.resolve_room_alias(alias).await {
            Ok(found) => found.room_id,
            Err(_) => return std::future::pending().await,
        },
        Err(room_id) => room_id.to_owned(),
    };
    let mut updates = client.subscribe_to_room_updates(&room_id);
    loop {
        let joined = client
            .get_room(&room_id)
            .is_some_and(|room| room.state() == RoomState::Joined);
        if joined {
            return room_id;
        }
        if let Err(RecvError::Closed) = updates.recv().await {
            return std::future::pending().await;
        }
    }
}

async fn wait_for_echo(client: &Client, room_id: &RoomId) {
    let _ =
        kova_platform::time::timeout(ECHO_TIMEOUT, client.await_room_remote_echo(room_id)).await;
}

async fn successor(
    client: &Client,
    room_id: &str,
) -> Result<(OwnedRoomId, Vec<OwnedServerName>), Error> {
    let room = known_room(client, room_id, JOIN_ACTION)?;
    let successor = room.successor_room().ok_or(Error::Refused {
        action: JOIN_ACTION,
        reason: "This room has not been replaced.",
    })?;
    let mut via: Vec<OwnedServerName> = room
        .get_state_event_static::<RoomTombstoneEventContent>()
        .await
        .ok()
        .flatten()
        .and_then(|raw| raw.deserialize().ok())
        .map(|event| event.sender().server_name().to_owned())
        .into_iter()
        .collect();
    add_servers(&mut via, via_servers(client, &successor.room_id).await);
    Ok((successor.room_id, via))
}

async fn via_servers(client: &Client, room_id: &RoomId) -> Vec<OwnedServerName> {
    let mut via: Vec<OwnedServerName> = room_id
        .server_name()
        .map(ToOwned::to_owned)
        .into_iter()
        .collect();
    for space in client.joined_space_rooms() {
        let child = space
            .get_state_event_static_for_key::<SpaceChildEventContent, _>(room_id)
            .await
            .ok()
            .flatten()
            .and_then(|raw| raw.deserialize().ok());
        if let Some(SyncOrStrippedState::Sync(SyncStateEvent::Original(event))) = child {
            add_servers(&mut via, event.content.via);
        }
    }
    if via.is_empty() {
        add_servers(&mut via, hierarchy_via(client, room_id).await);
    }
    via
}

async fn hierarchy_via(client: &Client, room_id: &RoomId) -> Vec<OwnedServerName> {
    for space in client.joined_space_rooms() {
        let mut from = None;
        loop {
            let mut request = get_hierarchy::v1::Request::new(space.room_id().to_owned());
            request.max_depth = Some(UInt::from(CATEGORY_DEPTH));
            request.from = from;
            let Ok(response) = client.send(request).await else {
                break;
            };
            let found = response
                .rooms
                .iter()
                .flat_map(|room| &room.children_state)
                .filter_map(|raw| raw.deserialize().ok())
                .find(|event| event.state_key == room_id && !event.content.via.is_empty());
            if let Some(event) = found {
                return event.content.via;
            }
            from = response.next_batch;
            if from.is_none() {
                break;
            }
        }
    }
    Vec::new()
}

fn add_servers(via: &mut Vec<OwnedServerName>, servers: Vec<OwnedServerName>) {
    for server in servers {
        if !via.contains(&server) {
            via.push(server);
        }
    }
}

fn invited_room(client: &Client, target: &RoomOrAliasId) -> Option<Room> {
    let room_id = <&RoomId>::try_from(target.as_str()).ok()?;
    client
        .get_room(room_id)
        .filter(|room| room.state() == RoomState::Invited)
}
