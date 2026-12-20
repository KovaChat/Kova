use matrix_sdk::{
    Client, Room,
    ruma::{
        Int, OwnedRoomId, UserId,
        api::{client::state::get_state_event_for_key, error::ErrorKind},
        events::{
            StateEventType,
            room::{
                member::{MembershipState, RoomMemberEventContent},
                power_levels::RoomPowerLevels,
            },
        },
    },
};
use serde::{Deserialize, Serialize};

use crate::one_line;
use crate::{Error, members};

use super::{Permission, edit, joined_room, structure};

const ADMIN_LEVEL: i64 = 100;
const MODERATOR_LEVEL: i64 = 50;
const CREATOR_LEVEL: i64 = i64::MAX;
const MEMBER_LEVEL: i64 = 0;
pub(crate) const ROLES_EVENT: &str = "dev.kova.roles";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Admin,
    Moderator,
    Member,
    Custom(i64),
}

impl Role {
    pub fn for_level(level: i64) -> Self {
        match level {
            ADMIN_LEVEL.. => Self::Admin,
            MODERATOR_LEVEL => Self::Moderator,
            MEMBER_LEVEL => Self::Member,
            other => Self::Custom(other),
        }
    }

    pub fn level(self) -> i64 {
        match self {
            Self::Admin => ADMIN_LEVEL,
            Self::Moderator => MODERATOR_LEVEL,
            Self::Member => MEMBER_LEVEL,
            Self::Custom(level) => level,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRole {
    pub name: String,
    pub level: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct RolesContent {
    #[serde(default)]
    roles: Vec<CustomRole>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moderation {
    Kick,
    Ban,
    Unban,
}

#[derive(Clone, Debug, Default)]
pub struct Roles {
    pub permissions: Vec<(Permission, i64)>,
    pub custom: Vec<CustomRole>,
    pub own_level: i64,
    pub change_levels: i64,
    pub kick: i64,
    pub ban: i64,
}

impl Roles {
    pub fn can_set_level(&self, target_level: i64, own_target: bool, new_level: i64) -> bool {
        self.own_level >= self.change_levels
            && target_level != CREATOR_LEVEL
            && new_level <= self.own_level
            && (own_target || target_level < self.own_level)
    }

    pub fn can_set_permission(&self, current: i64, new_level: i64) -> bool {
        self.own_level >= self.change_levels
            && current <= self.own_level
            && new_level <= self.own_level
    }

    pub fn can_kick(&self, target_level: i64) -> bool {
        self.own_level >= self.kick && target_level < self.own_level
    }

    pub fn can_ban(&self, target_level: i64) -> bool {
        self.own_level >= self.ban && target_level < self.own_level
    }
}

pub(crate) async fn load(
    client: &Client,
    room_id: &str,
    server_id: Option<&str>,
) -> Result<Roles, Error> {
    let action = "load the roles";
    let room = joined_room(client, room_id, action)?;
    let levels = power_levels(&room, action).await?;
    let own = client.user_id().expect("session is logged in");
    let server = joined_room(client, server_id.unwrap_or(room_id), action)?;
    Ok(Roles {
        permissions: Permission::ALL
            .iter()
            .map(|permission| (*permission, permission.read(&levels)))
            .collect(),
        custom: custom_roles(client, server.room_id().to_owned()).await?,
        own_level: members::level(levels.for_user(own)),
        change_levels: levels.for_state(StateEventType::RoomPowerLevels).into(),
        kick: levels.kick.into(),
        ban: levels.ban.into(),
    })
}

pub(crate) async fn custom_roles(
    client: &Client,
    room_id: OwnedRoomId,
) -> Result<Vec<CustomRole>, Error> {
    let request =
        get_state_event_for_key::v3::Request::new(room_id, ROLES_EVENT.into(), String::new());
    match client.send(request).await {
        Ok(response) => Ok(parse_roles(response.event_or_content.get())),
        Err(error) if matches!(error.client_api_error_kind(), Some(ErrorKind::NotFound)) => {
            Ok(Vec::new())
        }
        Err(error) => Err(Error::matrix("load the roles")(&error)),
    }
}

fn parse_roles(json: &str) -> Vec<CustomRole> {
    let mut roles = serde_json::from_str::<RolesContent>(json)
        .unwrap_or_default()
        .roles;
    for role in &mut roles {
        role.name = one_line(&role.name);
    }
    roles.retain(|role| !role.name.is_empty());
    sort_roles(&mut roles);
    roles
}

fn sort_roles(roles: &mut [CustomRole]) {
    roles.sort_by(|left, right| {
        right
            .level
            .cmp(&left.level)
            .then(left.name.cmp(&right.name))
    });
}

pub(crate) async fn save_custom(
    client: &Client,
    server_id: &str,
    mut roles: Vec<CustomRole>,
) -> Result<(), Error> {
    let action = "save the roles";
    let room = joined_room(client, server_id, action)?;
    sort_roles(&mut roles);
    let content = serde_json::to_value(RolesContent { roles })
        .map_err(|error| Error::matrix(action)(&error))?;
    room.send_state_event_raw(ROLES_EVENT, "", content)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    Ok(())
}

pub(crate) async fn set_level(
    client: &Client,
    room_id: &str,
    user_id: &str,
    level: i64,
) -> Result<(), Error> {
    let action = "change the role";
    let room = joined_room(client, room_id, action)?;
    let user = <&UserId>::try_from(user_id).map_err(|error| Error::matrix(action)(&error))?;
    room.update_power_levels(vec![(user, int(level, action)?)])
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    Ok(())
}

pub(crate) async fn set_permission(
    client: &Client,
    room_id: &str,
    permission: Permission,
    level: i64,
) -> Result<(), Error> {
    let action = "change the permission";
    let room = joined_room(client, room_id, action)?;
    let levels = power_levels(&room, action).await?;
    let own = client.user_id().expect("session is logged in");
    let mut content = edit::content(client, &room, action).await?;
    match edit::permission(&levels, own, permission, level, &mut content) {
        Ok(true) => edit::send(&room, content, action).await,
        Ok(false) => Ok(()),
        Err(_) => Err(Error::Refused {
            action,
            reason: "Your own role is too low for that.",
        }),
    }
}

pub(crate) async fn moderate(
    client: &Client,
    room_id: &str,
    user_id: &str,
    moderation: Moderation,
    reason: Option<&str>,
) -> Result<(), Error> {
    let action = match moderation {
        Moderation::Kick => "kick the member",
        Moderation::Ban => "ban the member",
        Moderation::Unban => "unban the member",
    };
    let room = joined_room(client, room_id, action)?;
    let user = <&UserId>::try_from(user_id).map_err(|error| Error::matrix(action)(&error))?;
    let reason = reason.map(str::trim).filter(|reason| !reason.is_empty());
    let channels = if room.is_space() {
        structure::server_rooms(client, &room).await
    } else {
        Vec::new()
    };
    apply(&room, user, moderation, reason)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    for channel in channels {
        let affected = membership(&channel, user).await.is_some_and(|current| {
            (current == MembershipState::Ban) == (moderation == Moderation::Unban)
                && current != MembershipState::Leave
        });
        if affected {
            let _ = apply(&channel, user, moderation, reason).await;
        }
    }
    Ok(())
}

async fn membership(room: &Room, user: &UserId) -> Option<MembershipState> {
    let request = get_state_event_for_key::v3::Request::new(
        room.room_id().to_owned(),
        StateEventType::RoomMember,
        user.to_string(),
    );
    let response = room.client().send(request).await.ok()?;
    serde_json::from_str::<RoomMemberEventContent>(response.event_or_content.get())
        .ok()
        .map(|content| content.membership)
}

async fn apply(
    room: &Room,
    user: &UserId,
    moderation: Moderation,
    reason: Option<&str>,
) -> matrix_sdk::Result<()> {
    match moderation {
        Moderation::Kick => room.kick_user(user, reason).await,
        Moderation::Ban => room.ban_user(user, reason).await,
        Moderation::Unban => room.unban_user(user, reason).await,
    }
}

pub(crate) async fn power_levels(
    room: &Room,
    action: &'static str,
) -> Result<RoomPowerLevels, Error> {
    room.power_levels()
        .await
        .map_err(|error| Error::matrix(action)(&error))
}

fn int(level: i64, action: &'static str) -> Result<Int, Error> {
    Int::new(level)
        .ok_or_else(|| Error::text(action, format!("{level} is not a valid power level")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles(own_level: i64) -> Roles {
        Roles {
            permissions: Vec::new(),
            custom: Vec::new(),
            own_level,
            change_levels: 100,
            kick: 50,
            ban: 50,
        }
    }

    #[test]
    fn levels_map_to_discord_roles() {
        assert_eq!(Role::for_level(100), Role::Admin);
        assert_eq!(Role::for_level(i64::MAX), Role::Admin);
        assert_eq!(Role::for_level(50), Role::Moderator);
        assert_eq!(Role::for_level(0), Role::Member);
        assert_eq!(Role::for_level(25), Role::Custom(25));
        assert_eq!(Role::Moderator.level(), 50);
    }

    #[test]
    fn admins_change_levels_only_below_their_own() {
        let admin = roles(100);
        assert!(admin.can_set_level(0, false, 50));
        assert!(admin.can_set_level(50, false, 100));
        assert!(!admin.can_set_level(100, false, 50));
        assert!(admin.can_set_level(100, true, 50));
        assert!(!roles(CREATOR_LEVEL).can_set_level(CREATOR_LEVEL, true, 100));
        assert!(!roles(50).can_set_level(0, false, 50));
        assert!(!roles(100).can_set_level(0, false, 101));
    }

    #[test]
    fn moderators_kick_and_ban_lower_members() {
        let moderator = roles(50);
        assert!(moderator.can_kick(0));
        assert!(!moderator.can_kick(50));
        assert!(moderator.can_ban(10));
        assert!(!roles(0).can_kick(0));
    }

    #[test]
    fn custom_roles_parse_sorted_and_skip_blank_names() {
        let roles = parse_roles(
            r#"{"roles":[{"name":"Helper","level":25},{"name":" ","level":5},{"name":"Trusted","level":75}]}"#,
        );
        let names: Vec<&str> = roles.iter().map(|role| role.name.as_str()).collect();
        assert_eq!(names, vec!["Trusted", "Helper"]);
        assert!(parse_roles("not json").is_empty());
        assert!(parse_roles("{}").is_empty());
    }

    #[test]
    fn permissions_above_your_level_stay_locked() {
        let admin = roles(100);
        assert!(admin.can_set_permission(50, 0));
        assert!(!roles(50).can_set_permission(0, 50));
        assert!(!admin.can_set_permission(100, 101));
    }
}
