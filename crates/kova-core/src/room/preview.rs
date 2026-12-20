use std::sync::Arc;

use matrix_sdk::{
    Client, RoomState,
    ruma::room::{JoinRuleSummary, RoomType},
};

use crate::one_line::line;
use crate::{Error, MediaRef, avatar, calls, links::parse_address, media_previews};

const PREVIEW_ACTION: &str = "load the room";
const KNOCK_ACTION: &str = "ask to join";
const NOT_AN_ADDRESS: &str = "That is not a room address or link.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinMode {
    Open,
    Invite,
    Knock,
    SpaceMembers,
    SpaceMembersOrKnock,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomRelation {
    Unknown,
    Joined,
    Invited,
    Knocked,
    Left,
    Banned,
}

#[derive(Clone, Debug)]
pub struct RoomPreview {
    pub id: Arc<str>,
    pub address: Option<Arc<str>>,
    pub name: Arc<str>,
    pub topic: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub members: u64,
    pub is_space: bool,
    pub is_voice: bool,
    pub join: JoinMode,
    pub relation: RoomRelation,
    pub can_peek: bool,
}

pub(crate) async fn load(client: &Client, address: &str) -> Result<RoomPreview, Error> {
    let (target, via) = parse_address(address).ok_or(Error::Refused {
        action: PREVIEW_ACTION,
        reason: NOT_AN_ADDRESS,
    })?;
    let preview = client
        .get_room_preview(&target, via)
        .await
        .map_err(|error| Error::matrix(PREVIEW_ACTION)(&error))?;
    let alias = preview
        .canonical_alias
        .as_ref()
        .map(|alias| Arc::from(alias.as_str()));
    Ok(RoomPreview {
        name: preview
            .name
            .as_deref()
            .and_then(line)
            .or_else(|| alias.clone())
            .unwrap_or_else(|| target.as_str().into()),
        id: preview.room_id.as_str().into(),
        address: alias,
        topic: preview.topic.unwrap_or_default().into(),
        avatar: avatar::media_ref(preview.avatar_url.as_deref()).filter(|_| match preview.state {
            Some(RoomState::Joined) => true,
            Some(RoomState::Invited) => media_previews::shows_invite_pictures(),
            _ => {
                let rule = preview.join_rule.as_ref().map(|rule| rule.as_str());
                media_previews::shows_picture_of(rule)
            }
        }),
        members: preview.num_joined_members,
        is_space: preview.room_type == Some(RoomType::Space),
        is_voice: calls::is_voice(preview.room_type.as_ref()),
        join: preview.join_rule.as_ref().map_or(JoinMode::Unknown, mode),
        can_peek: preview.is_world_readable == Some(true),
        relation: match preview.state {
            Some(RoomState::Joined) => RoomRelation::Joined,
            Some(RoomState::Invited) => RoomRelation::Invited,
            Some(RoomState::Knocked) => RoomRelation::Knocked,
            Some(RoomState::Left) => RoomRelation::Left,
            Some(RoomState::Banned) => RoomRelation::Banned,
            None => RoomRelation::Unknown,
        },
    })
}

fn mode(rule: &JoinRuleSummary) -> JoinMode {
    match rule {
        JoinRuleSummary::Public => JoinMode::Open,
        JoinRuleSummary::Invite | JoinRuleSummary::Private => JoinMode::Invite,
        JoinRuleSummary::Knock => JoinMode::Knock,
        JoinRuleSummary::Restricted(_) => JoinMode::SpaceMembers,
        JoinRuleSummary::KnockRestricted(_) => JoinMode::SpaceMembersOrKnock,
        _ => JoinMode::Unknown,
    }
}

pub(crate) async fn knock(
    client: &Client,
    address: &str,
    reason: Option<String>,
) -> Result<(), Error> {
    let (target, via) = parse_address(address).ok_or(Error::Refused {
        action: KNOCK_ACTION,
        reason: NOT_AN_ADDRESS,
    })?;
    client
        .knock(
            target,
            reason.filter(|reason| !reason.trim().is_empty()),
            via,
        )
        .await
        .map(drop)
        .map_err(|error| Error::matrix(KNOCK_ACTION)(&error))
}
