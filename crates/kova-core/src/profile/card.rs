use std::sync::Arc;

use futures_util::{StreamExt, stream};
use matrix_sdk::{
    Client, Room,
    deserialized_responses::RawAnySyncOrStrippedState,
    ruma::{
        EventId, OwnedMxcUri, UserId,
        api::client::{
            membership::get_mutual_rooms,
            state::get_state_event_for_key::{self, v3::StateEventFormat},
        },
        events::{StateEventType, room::member::MembershipState},
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use rustc_hash::FxHashSet;
use serde_json::Value;

use crate::one_line::{line, room_name};
use crate::{Error, MediaRef, avatar, members, server};

use super::{MutualRoom, UserCard, fields, known_room, servers};

const ACTION: &str = "load the profile";
const MAX_MUTUAL_PAGES: usize = 5;
const CONCURRENCY: usize = 4;
const MAX_MEMBER_HOPS: usize = 8;

pub struct Request {
    pub user_id: Arc<str>,
    pub room_id: Option<Arc<str>>,
    pub server_id: Option<Arc<str>>,
}

enum Step {
    Joined(u64),
    Earlier(String),
}

pub async fn load(
    client: &Client,
    spaces: &SpaceService,
    request: Request,
) -> Result<UserCard, Error> {
    let user = UserId::parse(&*request.user_id).map_err(|error| Error::matrix(ACTION)(&error))?;
    let profile = client.account().fetch_user_profile_of(&user).await.ok();
    let field = |key: &str| profile.as_ref().and_then(|profile| profile.get(key));
    let name = fields::text(field(fields::DISPLAY_NAME));
    let avatar = media(field(fields::AVATAR_URL));
    let server = request
        .server_id
        .as_deref()
        .and_then(|id| known_room(client, id));
    let context: Vec<Room> = server
        .iter()
        .cloned()
        .chain(
            request
                .room_id
                .as_deref()
                .and_then(|id| known_room(client, id)),
        )
        .collect();
    let mut card = UserCard {
        user_id: request.user_id,
        time_zone: fields::text(field(fields::TIME_ZONE)),
        pronouns: fields::pronouns(
            field(fields::PRONOUNS_STABLE),
            field(fields::PRONOUNS_UNSTABLE),
        ),
        banner: fields::banner(field(fields::BANNER_STABLE), field(fields::BANNER_UNSTABLE)),
        ..UserCard::default()
    };
    for room in &context {
        if let Ok(Some(member)) = room.get_member_no_sync(&user).await {
            card.room_name = member
                .display_name()
                .and_then(line)
                .filter(|room_name| Some(&**room_name) != name.as_deref());
            card.room_avatar = avatar::media_ref(member.avatar_url())
                .filter(|room_avatar| Some(&room_avatar.key) != avatar.as_ref().map(|a| &a.key));
            break;
        }
    }
    for room in &context {
        if let Some(since) = member_since(room, &user).await {
            card.member_since_ms = Some(since);
            break;
        }
    }
    if let Some(server) = &server {
        let level = server
            .power_levels()
            .await
            .ok()
            .map(|levels| members::level(levels.for_user(&user)));
        let custom = server::custom_roles(client, server.room_id().to_owned())
            .await
            .unwrap_or_default();
        card.custom_role = level.and_then(|level| {
            custom
                .into_iter()
                .find(|role| role.level == level)
                .map(|role| Arc::from(role.name))
        });
        card.power_level = level;
    }
    if client.user_id() != Some(&*user) {
        let listed = server_mutual_rooms(client, &user).await;
        card.mutual_rooms = listed.as_ref().map(|rooms| named(client, rooms));
        let (mut joined, direct) = shared_rooms(client, &user, listed.unwrap_or_default()).await;
        let servers = servers::load(spaces).await;
        let unsure: Vec<Room> = servers
            .iter()
            .filter(|server| !server.is_mutual(&joined))
            .filter_map(|server| known_room(client, &server.id))
            .collect();
        joined.extend(
            stream::iter(unsure)
                .map(|space| joined_space(space, &user))
                .buffer_unordered(CONCURRENCY)
                .filter_map(std::future::ready)
                .collect::<Vec<Arc<str>>>()
                .await,
        );
        card.mutual_servers = servers::mutual(&servers, &joined);
        card.mutual_direct = direct;
    }
    card.name = name;
    card.avatar = avatar;
    Ok(card)
}

fn media(value: Option<&Value>) -> Option<MediaRef> {
    let uri = OwnedMxcUri::from(value?.as_str()?);
    avatar::media_ref(Some(&uri))
}

fn named(client: &Client, rooms: &FxHashSet<Arc<str>>) -> Vec<MutualRoom> {
    let mut named: Vec<MutualRoom> = rooms
        .iter()
        .filter_map(|id| known_room(client, id))
        .filter(|room| !room.is_space() && room.direct_targets_length() == 0)
        .map(|room| MutualRoom {
            id: room.room_id().as_str().into(),
            name: room_name(&room),
            avatar: avatar::media_ref(room.avatar_url().as_deref()),
        })
        .collect();
    named.sort_by_key(|room| room.name.to_lowercase());
    named
}

async fn shared_rooms(
    client: &Client,
    user: &UserId,
    mut joined: FxHashSet<Arc<str>>,
) -> (FxHashSet<Arc<str>>, Vec<Arc<str>>) {
    let mut direct = Vec::new();
    for room in client.joined_rooms() {
        let is_target = room
            .direct_targets()
            .iter()
            .any(|target| target.as_user_id() == Some(user));
        let is_member = is_target
            || matches!(
                room.get_member_no_sync(user).await,
                Ok(Some(member)) if *member.membership() == MembershipState::Join
            );
        if !is_member {
            continue;
        }
        joined.insert(Arc::from(room.room_id().as_str()));
        if room.direct_targets_length() > 0 {
            direct.push(room_name(&room));
        }
    }
    (joined, direct)
}

async fn server_mutual_rooms(client: &Client, user: &UserId) -> Option<FxHashSet<Arc<str>>> {
    let mut rooms = FxHashSet::default();
    let mut from = None;
    for page in 0..MAX_MUTUAL_PAGES {
        let mut request = get_mutual_rooms::v1::Request::new(user.to_owned());
        request.from = from;
        let response = match client.send(request).await {
            Ok(response) => response,
            Err(_) if page == 0 => return older_mutual_rooms(client, user).await,
            Err(_) => break,
        };
        rooms.extend(response.joined.iter().map(|room| Arc::from(room.as_str())));
        from = response.next_batch;
        if from.is_none() {
            break;
        }
    }
    Some(rooms)
}

async fn older_mutual_rooms(client: &Client, user: &UserId) -> Option<FxHashSet<Arc<str>>> {
    let request = get_mutual_rooms::msc2666::Request::new(user.to_owned());
    let response = client.send(request).await.ok()?;
    let rooms = response.joined.iter();
    Some(rooms.map(|room| Arc::from(room.as_str())).collect())
}

async fn joined_space(space: Room, user: &UserId) -> Option<Arc<str>> {
    let member = member_event(&space, user).await?;
    (member["content"]["membership"].as_str() == Some("join"))
        .then(|| space.room_id().as_str().into())
}

async fn member_event(room: &Room, user: &UserId) -> Option<Value> {
    if let Ok(Some(RawAnySyncOrStrippedState::Sync(raw))) = room
        .get_state_event(StateEventType::RoomMember, user.as_str())
        .await
    {
        return serde_json::from_str(raw.json().get()).ok();
    }
    let mut request = get_state_event_for_key::v3::Request::new(
        room.room_id().to_owned(),
        StateEventType::RoomMember,
        user.to_string(),
    );
    request.format = StateEventFormat::Event;
    let response = room.client().send(request).await.ok()?;
    serde_json::from_str(response.event_or_content.get()).ok()
}

async fn member_since(room: &Room, user: &UserId) -> Option<u64> {
    let mut event = member_event(room, user).await?;
    for _ in 0..MAX_MEMBER_HOPS {
        match join_step(&event)? {
            Step::Joined(timestamp) => return Some(timestamp),
            Step::Earlier(id) => {
                let id = EventId::parse(&id).ok()?;
                let fetched = room.load_or_fetch_event(&id, None).await.ok()?;
                event = serde_json::from_str(fetched.raw().json().get()).ok()?;
            }
        }
    }
    None
}

fn join_step(event: &Value) -> Option<Step> {
    if event["content"]["membership"].as_str() != Some("join") {
        return None;
    }
    let timestamp = event["origin_server_ts"].as_u64()?;
    let unsigned = &event["unsigned"];
    let was_joined = unsigned["prev_content"]["membership"].as_str() == Some("join");
    Some(match unsigned["replaces_state"].as_str() {
        Some(previous) if was_joined => Step::Earlier(previous.to_owned()),
        _ => Step::Joined(timestamp),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn profile_changes_point_back_to_the_real_join() {
        let joined = json!({
            "content": {"membership": "join"},
            "origin_server_ts": 100,
            "unsigned": {"prev_content": {"membership": "invite"}, "replaces_state": "$invite"}
        });
        assert!(matches!(join_step(&joined), Some(Step::Joined(100))));
        let renamed = json!({
            "content": {"membership": "join", "displayname": "New"},
            "origin_server_ts": 200,
            "unsigned": {"prev_content": {"membership": "join"}, "replaces_state": "$join"}
        });
        assert!(matches!(join_step(&renamed), Some(Step::Earlier(id)) if id == "$join"));
        let bare = json!({"content": {"membership": "join"}, "origin_server_ts": 300});
        assert!(matches!(join_step(&bare), Some(Step::Joined(300))));
        let left = json!({"content": {"membership": "leave"}, "origin_server_ts": 400});
        assert!(join_step(&left).is_none());
    }
}
