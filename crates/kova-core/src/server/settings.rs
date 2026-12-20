use std::sync::Arc;

use matrix_sdk::{
    Client, Room,
    ruma::{
        OwnedRoomId, RoomId, RoomVersionId, UserId,
        api::client::membership::invite_user::{
            self,
            v3::{InvitationRecipient, InviteUserId},
        },
        events::{
            StateEventType,
            room::{
                guest_access::{GuestAccess, RoomGuestAccessEventContent},
                history_visibility::HistoryVisibility,
            },
        },
        room::{AllowRule, JoinRule, Restricted},
    },
};
use matrix_sdk_ui::spaces::SpaceService;

use crate::one_line;
use crate::{AvatarChange, Error, MediaRef, avatar, encryption, media, room_state};

use super::{joined_room, levels, roles, structure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Public,
    InviteOnly,
    ServerMembers,
    Knock,
    KnockOrServerMembers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum History {
    Anyone,
    Members,
    SinceInvited,
    SinceJoined,
}

impl From<&JoinRule> for Access {
    fn from(rule: &JoinRule) -> Self {
        match rule {
            JoinRule::Public => Self::Public,
            JoinRule::Restricted(_) => Self::ServerMembers,
            JoinRule::KnockRestricted(_) => Self::KnockOrServerMembers,
            JoinRule::Knock => Self::Knock,
            _ => Self::InviteOnly,
        }
    }
}

impl From<&HistoryVisibility> for History {
    fn from(visibility: &HistoryVisibility) -> Self {
        match visibility {
            HistoryVisibility::WorldReadable => Self::Anyone,
            HistoryVisibility::Invited => Self::SinceInvited,
            HistoryVisibility::Joined => Self::SinceJoined,
            _ => Self::Members,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RoomSettings {
    pub name: Arc<str>,
    pub topic: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub access: Access,
    pub allowed_spaces: Vec<Arc<str>>,
    pub encrypted: bool,
    pub history: History,
    pub is_space: bool,
    pub can_edit: bool,
    pub can_manage_channels: bool,
    pub can_invite: bool,
    pub weak_levels: Vec<Arc<str>>,
    pub closed_calls: Vec<Arc<str>>,
    pub guests: bool,
    pub version: Arc<str>,
    pub newest_version: Option<Arc<str>>,
    pub can_upgrade: bool,
}

#[derive(Debug)]
pub struct SettingsUpdate {
    pub name: String,
    pub topic: String,
    pub avatar: AvatarChange,
    pub access: Access,
    pub allowed_spaces: Vec<Arc<str>>,
    pub encrypted: bool,
    pub history: History,
    pub guests: Option<bool>,
}

pub(crate) async fn load(client: &Client, room_id: &str) -> Result<RoomSettings, Error> {
    let action = "load the settings";
    let room = joined_room(client, room_id, action)?;
    let power = roles::power_levels(&room, action).await?;
    let own = client.user_id().expect("session is logged in");
    let encrypted = room
        .latest_encryption_state()
        .await
        .map_err(|error| Error::matrix(action)(&error))?
        .is_encrypted();
    let version = room.version().unwrap_or(RoomVersionId::V1);
    Ok(RoomSettings {
        name: one_line(&room.name().unwrap_or_default()).into(),
        topic: room.topic().unwrap_or_default().into(),
        avatar: avatar::media_ref(room.avatar_url().as_deref()),
        access: room
            .join_rule()
            .as_ref()
            .map_or(Access::InviteOnly, Access::from),
        allowed_spaces: allowed_spaces(room.join_rule()),
        encrypted,
        history: History::from(&room.history_visibility_or_default()),
        is_space: room.is_space(),
        can_edit: power.user_can_send_state(own, StateEventType::RoomName),
        can_manage_channels: power.user_can_send_state(own, StateEventType::SpaceChild),
        can_invite: power.user_can_invite(own),
        guests: guests_can_join(client, &room, action).await?,
        version: version.as_str().into(),
        newest_version: newest_version(client, &version).await,
        can_upgrade: power.user_can_send_state(own, StateEventType::RoomTombstone),
        weak_levels: levels::weak_rooms(client, &room).await,
        closed_calls: levels::rooms_without_calls(client, &room).await,
    })
}

async fn guests_can_join(
    client: &Client,
    room: &Room,
    action: &'static str,
) -> Result<bool, Error> {
    let content: Option<RoomGuestAccessEventContent> =
        room_state::event_content(client, room.room_id(), StateEventType::RoomGuestAccess)
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
    Ok(content.is_some_and(|content| content.guest_access == GuestAccess::CanJoin))
}

pub(crate) async fn set_topic(client: &Client, room_id: &str, topic: &str) -> Result<(), Error> {
    let action = "change the topic";
    joined_room(client, room_id, action)?
        .set_room_topic(topic.trim())
        .await
        .map(drop)
        .map_err(|error| Error::matrix(action)(&error))
}

pub(crate) async fn save(
    client: &Client,
    spaces: &SpaceService,
    room_id: &str,
    update: SettingsUpdate,
) -> Result<(), Error> {
    let action = "save the settings";
    let current = load(client, room_id).await?;
    let room = joined_room(client, room_id, action)?;
    let failed = |error: matrix_sdk::Error| Error::matrix(action)(&error);
    if update.name.trim() != current.name.trim() {
        room.set_name(update.name.trim().to_string())
            .await
            .map_err(failed)?;
    }
    if update.topic.trim() != current.topic.trim() {
        room.set_room_topic(update.topic.trim())
            .await
            .map_err(failed)?;
    }
    match &update.avatar {
        AvatarChange::Keep => {}
        AvatarChange::Set(path) => {
            let url = media::store_picture(client, path).await?;
            room.set_avatar_url(&url, None).await.map_err(failed)?;
        }
        AvatarChange::Remove => {
            room.remove_avatar().await.map_err(failed)?;
        }
    }
    let spaces_changed = matches!(
        update.access,
        Access::ServerMembers | Access::KnockOrServerMembers
    ) && update.allowed_spaces != current.allowed_spaces;
    if update.access != current.access || spaces_changed {
        let rule = join_rule(spaces, &room, update.access, &update.allowed_spaces).await?;
        room.privacy_settings()
            .update_join_rule(rule)
            .await
            .map_err(failed)?;
    }
    if update.encrypted && !current.encrypted {
        room.enable_encryption().await.map_err(failed)?;
    }
    if let Some(guests) = update.guests
        && guests != current.guests
    {
        room.send_state_event(RoomGuestAccessEventContent::new(if guests {
            GuestAccess::CanJoin
        } else {
            GuestAccess::Forbidden
        }))
        .await
        .map_err(failed)?;
    }
    if update.history != current.history {
        room.privacy_settings()
            .update_room_history_visibility(match update.history {
                History::Anyone => HistoryVisibility::WorldReadable,
                History::Members => HistoryVisibility::Shared,
                History::SinceInvited => HistoryVisibility::Invited,
                History::SinceJoined => HistoryVisibility::Joined,
            })
            .await
            .map_err(failed)?;
    }
    Ok(())
}

fn allowed_spaces(rule: Option<JoinRule>) -> Vec<Arc<str>> {
    let Some(JoinRule::Restricted(restricted) | JoinRule::KnockRestricted(restricted)) = rule
    else {
        return Vec::new();
    };
    restricted
        .allow
        .iter()
        .filter_map(|rule| match rule {
            AllowRule::RoomMembership(member) => Some(member.room_id.as_str().into()),
            _ => None,
        })
        .collect()
}

async fn newest_version(client: &Client, current: &RoomVersionId) -> Option<Arc<str>> {
    let versions = client
        .homeserver_capabilities()
        .room_versions()
        .await
        .ok()?;
    let number = |version: &RoomVersionId| version.as_str().parse::<u32>().ok();
    (number(&versions.default)? > number(current)?).then(|| versions.default.as_str().into())
}

async fn join_rule(
    spaces: &SpaceService,
    room: &Room,
    access: Access,
    allowed: &[Arc<str>],
) -> Result<JoinRule, Error> {
    Ok(match access {
        Access::Public => JoinRule::Public,
        Access::InviteOnly => JoinRule::Invite,
        Access::Knock => JoinRule::Knock,
        Access::ServerMembers | Access::KnockOrServerMembers => {
            let chosen: Vec<OwnedRoomId> = allowed
                .iter()
                .filter_map(|id| RoomId::parse(&**id).ok())
                .collect();
            let parents = if chosen.is_empty() {
                spaces.joined_parent_ids_of_child(room.room_id()).await
            } else {
                chosen
            };
            if parents.is_empty() {
                return Err(Error::text("save the settings", "no space is picked"));
            }
            let allowed = Restricted::new(
                parents
                    .into_iter()
                    .map(AllowRule::room_membership)
                    .collect(),
            );
            if access == Access::KnockOrServerMembers {
                JoinRule::KnockRestricted(allowed)
            } else {
                JoinRule::Restricted(allowed)
            }
        }
    })
}

pub(crate) async fn invite(client: &Client, room_id: &str, user_id: &str) -> Result<(), Error> {
    let action = "invite them";
    let room = joined_room(client, room_id, action)?;
    let user =
        <&UserId>::try_from(user_id.trim()).map_err(|error| Error::matrix(action)(&error))?;
    send_invite(&room, user)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    if room.is_space() {
        for channel in structure::server_rooms(client, &room).await {
            if channel.join_rule() == Some(JoinRule::Invite) {
                let _ = send_invite(&channel, user).await;
            }
        }
    }
    Ok(())
}

async fn send_invite(room: &Room, user: &UserId) -> Result<(), matrix_sdk::Error> {
    let shared = room.invite_user_by_id(user).await;
    if shared.is_ok() || !room.encryption_state().is_encrypted() {
        return shared;
    }
    if encryption::refresh_backup(&room.client()).await
        && room.invite_user_by_id(user).await.is_ok()
    {
        return Ok(());
    }
    let recipient = InvitationRecipient::UserId(InviteUserId::new(user.to_owned()));
    let request = invite_user::v3::Request::new(room.room_id().to_owned(), recipient);
    room.client().send(request).await?;
    room.mark_members_missing();
    Ok(())
}
