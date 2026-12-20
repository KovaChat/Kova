use std::{path::Path, sync::Arc};

use matrix_sdk::{
    Client, Room,
    ruma::{
        OwnedUserId, RoomVersionId, SpaceChildOrder,
        api::client::room::{
            Visibility,
            create_room::v3::{Request, RoomPreset},
        },
        events::{AnyInitialStateEvent, space::child::SpaceChildEventContent},
        room::JoinRule,
        room_version_rules::AuthorizationRules,
        serde::Raw,
    },
};
use serde_json::{Value, json};

use crate::{ChannelKind, Error, calls::VOICE_ROOM_TYPE, media};

use super::{
    CALL_MEMBER_EVENT, joined_room,
    levels::{ADMIN_EVENTS, admin_level},
    order, structure,
};

const ADMIN_LEVEL: i64 = 100;
const MODERATOR_LEVEL: i64 = 50;
const MEMBER_LEVEL: i64 = 0;
const DEFAULT_CHANNEL: &str = "general";
const MEGOLM: &str = "m.megolm.v1.aes-sha2";

pub(crate) struct NewChannel {
    pub name: String,
    pub topic: String,
    pub kind: ChannelKind,
    pub encrypted: bool,
    pub voice: bool,
    pub version: Option<Arc<str>>,
    pub creators: Vec<Arc<str>>,
    pub public: Option<bool>,
}

pub(crate) async fn server(
    client: &Client,
    name: String,
    avatar: Option<&Path>,
    public: bool,
) -> Result<Arc<str>, Error> {
    let action = "create the space";
    let mut initial_state = Vec::new();
    if let Some(path) = avatar {
        let url = media::store_picture(client, path).await?;
        initial_state.push(state("m.room.avatar", "", json!({ "url": url })));
    }
    let mut request = Request::new();
    request.name = Some(name);
    request.creation_content = Some(raw(json!({ "type": "m.space" })));
    request.power_level_content_override = Some(raw(json!({
        "events_default": ADMIN_LEVEL,
        "invite": MEMBER_LEVEL,
    })));
    request.initial_state = initial_state;
    request.preset = Some(preset(public));
    request.visibility = Visibility::Private;
    let space = client
        .create_room(request)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    let space_id: Arc<str> = space.room_id().as_str().into();
    channel(
        client,
        &space_id,
        None,
        NewChannel {
            name: DEFAULT_CHANNEL.to_string(),
            topic: String::new(),
            kind: ChannelKind::Room,
            encrypted: !public,
            voice: false,
            version: None,
            creators: Vec::new(),
            public: Some(public),
        },
    )
    .await?;
    Ok(space_id)
}

pub(crate) async fn channel(
    client: &Client,
    space_id: &str,
    parent_id: Option<&str>,
    new: NewChannel,
) -> Result<Arc<str>, Error> {
    let action = "create the room";
    let space = joined_room(client, space_id, action)?;
    let parent = match parent_id {
        Some(parent_id) => joined_room(client, parent_id, action)?,
        None => space.clone(),
    };
    let server = client
        .user_id()
        .expect("session is logged in")
        .server_name()
        .to_owned();
    let public = new
        .public
        .unwrap_or_else(|| space.join_rule() == Some(JoinRule::Public));
    let mut initial_state = vec![state(
        "m.space.parent",
        parent.room_id().as_str(),
        json!({ "via": [server], "canonical": true }),
    )];
    if !public {
        initial_state.push(state(
            "m.room.join_rules",
            "",
            json!({
                "join_rule": "restricted",
                "allow": [{ "type": "m.room_membership", "room_id": space_id }],
            }),
        ));
    }
    let room = create(client, new, public, initial_state).await?;
    let siblings = structure::children(client, &parent).await?;
    let mut content = SpaceChildEventContent::new(vec![server]);
    if siblings.iter().all(|child| child.order().is_some()) {
        let last = siblings.last().and_then(|child| child.order());
        content.order = order::between(last, None).and_then(|key| SpaceChildOrder::parse(key).ok());
    }
    parent
        .send_state_event_for_key(room.room_id(), content)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    Ok(room.room_id().as_str().into())
}

pub(crate) async fn room(client: &Client, new: NewChannel) -> Result<Arc<str>, Error> {
    let public = new.public.unwrap_or(false);
    let room = create(client, new, public, Vec::new()).await?;
    Ok(room.room_id().as_str().into())
}

async fn create(
    client: &Client,
    new: NewChannel,
    public: bool,
    initial_state: Vec<Raw<AnyInitialStateEvent>>,
) -> Result<Room, Error> {
    let action = "create the room";
    let version = match &new.version {
        Some(version) => Some(
            RoomVersionId::try_from(&**version).map_err(|error| Error::matrix(action)(&error))?,
        ),
        None => None,
    };
    let rules = match &version {
        Some(version) => version
            .rules()
            .map_or(AuthorizationRules::V11, |rules| rules.authorization),
        None => default_rules(client).await,
    };
    let mut request = request(new, public, initial_state, &rules);
    request.room_version = version;
    client
        .create_room(request)
        .await
        .map_err(|error| Error::matrix(action)(&error))
}

fn request(
    new: NewChannel,
    public: bool,
    mut initial_state: Vec<Raw<AnyInitialStateEvent>>,
    rules: &AuthorizationRules,
) -> Request {
    let category = new.kind == ChannelKind::Category;
    if new.encrypted && !category {
        initial_state.push(state(
            "m.room.encryption",
            "",
            json!({ "algorithm": MEGOLM }),
        ));
    }
    let mut request = Request::new();
    let mut creation = json!({});
    if rules.explicitly_privilege_room_creators && !new.creators.is_empty() {
        creation["additional_creators"] = json!(new.creators);
        request.invite = new
            .creators
            .iter()
            .filter_map(|creator| OwnedUserId::try_from(&**creator).ok())
            .collect();
    }
    request.name = Some(new.name);
    request.topic = Some(new.topic).filter(|topic| !topic.trim().is_empty());
    request.initial_state = initial_state;
    request.preset = Some(preset(public));
    if category {
        creation["type"] = "m.space".into();
        request.power_level_content_override = Some(raw(json!({ "events_default": ADMIN_LEVEL })));
    } else {
        if new.voice {
            creation["type"] = VOICE_ROOM_TYPE.into();
        }
        request.power_level_content_override = Some(raw(json!({
            "events": event_levels(rules),
        })));
    }
    if creation
        .as_object()
        .is_some_and(|content| !content.is_empty())
    {
        request.creation_content = Some(raw(creation));
    }
    request
}

async fn default_rules(client: &Client) -> AuthorizationRules {
    client
        .homeserver_capabilities()
        .room_versions()
        .await
        .ok()
        .and_then(|versions| versions.default.rules())
        .map_or(AuthorizationRules::V11, |rules| rules.authorization)
}

fn event_levels(rules: &AuthorizationRules) -> Value {
    let mut levels = json!({
        CALL_MEMBER_EVENT: MEMBER_LEVEL,
        "m.room.name": MODERATOR_LEVEL,
        "m.room.avatar": MODERATOR_LEVEL,
        "m.room.canonical_alias": MODERATOR_LEVEL,
    });
    for event_type in ADMIN_EVENTS {
        levels[event_type] = admin_level(event_type, rules).into();
    }
    levels
}

fn preset(public: bool) -> RoomPreset {
    if public {
        RoomPreset::PublicChat
    } else {
        RoomPreset::PrivateChat
    }
}

fn state<T>(event_type: &str, state_key: &str, content: Value) -> Raw<T> {
    raw(json!({ "type": event_type, "state_key": state_key, "content": content }))
}

fn raw<T>(value: Value) -> Raw<T> {
    Raw::new(&value)
        .expect("json values serialize")
        .cast_unchecked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_join_calls_while_sensitive_events_stay_with_admins() {
        let levels = event_levels(&AuthorizationRules::V11);
        assert_eq!(levels[CALL_MEMBER_EVENT], MEMBER_LEVEL);
        assert_eq!(levels["m.room.power_levels"], ADMIN_LEVEL);
        assert_eq!(levels["m.room.tombstone"], ADMIN_LEVEL);
        assert_eq!(
            event_levels(&AuthorizationRules::V12)["m.room.tombstone"],
            150
        );
    }

    #[test]
    fn a_room_without_a_space_is_encrypted_and_invite_only() {
        let new = NewChannel {
            name: "Friends".into(),
            topic: String::new(),
            kind: ChannelKind::Room,
            encrypted: true,
            voice: false,
            version: None,
            creators: Vec::new(),
            public: None,
        };
        let request = request(new, false, Vec::new(), &AuthorizationRules::V11);
        assert_eq!(request.preset, Some(RoomPreset::PrivateChat));
        let states: Vec<Value> = request
            .initial_state
            .iter()
            .map(|state| state.deserialize_as_unchecked().unwrap())
            .collect();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0]["type"], "m.room.encryption");
        assert_eq!(states[0]["content"]["algorithm"], MEGOLM);
    }
}
