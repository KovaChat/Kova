mod sentence;

pub use sentence::Verb;

use std::sync::Arc;

use matrix_sdk::ruma::{
    Int, OwnedUserId,
    events::{StateEventContentChange, room::guest_access::GuestAccess},
};
use matrix_sdk_ui::timeline::{
    AnyOtherStateEventContentChange, EventTimelineItem, MembershipChange as SdkMembership,
    RoomMembershipChange, RoomPinnedEventsChange, TimelineItemContent,
};

use crate::one_line::{line, name_or, one_line};
use crate::{Access, History};

#[derive(Clone, Debug)]
pub struct Notice {
    pub sender_id: Arc<str>,
    pub sender_name: Arc<str>,
    pub subject_id: Arc<str>,
    pub subject_name: Arc<str>,
    pub timestamp_ms: u64,
    pub change: StateChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateChange {
    Joined,
    Left,
    Invited,
    Kicked,
    Banned,
    Unbanned,
    Renamed {
        from: Option<Arc<str>>,
        to: Option<Arc<str>>,
    },
    AvatarChanged,
    RoomName(Arc<str>),
    Topic(Arc<str>),
    RoomAvatar,
    Encrypted,
    Pinned,
    Unpinned,
    PinsChanged,
    Created,
    Roles(Vec<RoleChange>),
    WhoCanJoin(Access),
    History(History),
    Address(Option<Arc<str>>),
    Guests(bool),
    ServerAccess,
    Replaced,
    AskedToJoin,
    StoppedAsking,
    RequestDeclined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleChange {
    pub user_id: Arc<str>,
    pub level: i64,
}

pub(crate) fn convert(event: &EventTimelineItem, sender_name: Arc<str>) -> Option<Notice> {
    let sender_id: Arc<str> = event.sender().as_str().into();
    let (subject_id, subject_name, change) = match event.content() {
        TimelineItemContent::MembershipChange(member) => {
            let subject_id: Arc<str> = member.user_id().as_str().into();
            let name = member
                .display_name()
                .map_or_else(|| subject_id.clone(), |name| name_or(&name, &subject_id));
            (subject_id, name, membership(member)?)
        }
        TimelineItemContent::ProfileChange(profile) => {
            let subject_id: Arc<str> = profile.user_id().as_str().into();
            let change = match (profile.displayname_change(), profile.avatar_url_change()) {
                (Some(name), _) => StateChange::Renamed {
                    from: name.old.as_deref().and_then(line),
                    to: name.new.as_deref().and_then(line),
                },
                (None, Some(_)) => StateChange::AvatarChanged,
                (None, None) => return None,
            };
            (subject_id, sender_name.clone(), change)
        }
        TimelineItemContent::OtherState(state) => (
            sender_id.clone(),
            sender_name.clone(),
            room_change(state.content())?,
        ),
        _ => return None,
    };
    Some(Notice {
        sender_id,
        sender_name,
        subject_id,
        subject_name,
        timestamp_ms: event.timestamp().get().into(),
        change,
    })
}

fn membership(member: &RoomMembershipChange) -> Option<StateChange> {
    Some(match member.change()? {
        SdkMembership::Joined | SdkMembership::InvitationAccepted => StateChange::Joined,
        SdkMembership::Left | SdkMembership::InvitationRejected => StateChange::Left,
        SdkMembership::Invited | SdkMembership::KnockAccepted => StateChange::Invited,
        SdkMembership::Kicked | SdkMembership::InvitationRevoked => StateChange::Kicked,
        SdkMembership::Banned | SdkMembership::KickedAndBanned => StateChange::Banned,
        SdkMembership::Unbanned => StateChange::Unbanned,
        SdkMembership::Knocked => StateChange::AskedToJoin,
        SdkMembership::KnockRetracted => StateChange::StoppedAsking,
        SdkMembership::KnockDenied => StateChange::RequestDeclined,
        _ => return None,
    })
}

fn room_change(content: &AnyOtherStateEventContentChange) -> Option<StateChange> {
    Some(match content {
        AnyOtherStateEventContentChange::RoomName(StateEventContentChange::Original {
            content,
            ..
        }) => StateChange::RoomName(one_line(&content.name).into()),
        AnyOtherStateEventContentChange::RoomTopic(StateEventContentChange::Original {
            content,
            ..
        }) => StateChange::Topic(one_line(&content.topic).into()),
        AnyOtherStateEventContentChange::RoomAvatar(_) => StateChange::RoomAvatar,
        AnyOtherStateEventContentChange::RoomEncryption(_) => StateChange::Encrypted,
        AnyOtherStateEventContentChange::RoomPinnedEvents(change) => match change.into() {
            RoomPinnedEventsChange::Added => StateChange::Pinned,
            RoomPinnedEventsChange::Removed => StateChange::Unpinned,
            RoomPinnedEventsChange::Changed => StateChange::PinsChanged,
        },
        AnyOtherStateEventContentChange::RoomCreate(_) => StateChange::Created,
        AnyOtherStateEventContentChange::RoomPowerLevels(StateEventContentChange::Original {
            content,
            prev_content,
        }) => {
            let before = |user: &OwnedUserId| {
                prev_content.as_ref().map_or(Int::MIN, |previous| {
                    previous
                        .users
                        .get(user)
                        .copied()
                        .unwrap_or(previous.users_default)
                })
            };
            let mut changes: Vec<RoleChange> = content
                .users
                .iter()
                .filter(|(user, level)| prev_content.is_some() && before(user) != **level)
                .map(|(user, level)| RoleChange {
                    user_id: user.as_str().into(),
                    level: (*level).into(),
                })
                .collect();
            let removed = prev_content
                .iter()
                .flat_map(|previous| &previous.users)
                .filter(|(user, level)| {
                    !content.users.contains_key(*user) && **level != content.users_default
                });
            changes.extend(removed.map(|(user, _)| RoleChange {
                user_id: user.as_str().into(),
                level: content.users_default.into(),
            }));
            StateChange::Roles(changes)
        }
        AnyOtherStateEventContentChange::RoomJoinRules(StateEventContentChange::Original {
            content,
            ..
        }) => StateChange::WhoCanJoin(Access::from(&content.join_rule)),
        AnyOtherStateEventContentChange::RoomHistoryVisibility(
            StateEventContentChange::Original { content, .. },
        ) => StateChange::History(History::from(&content.history_visibility)),
        AnyOtherStateEventContentChange::RoomCanonicalAlias(
            StateEventContentChange::Original { content, .. },
        ) => StateChange::Address(content.alias.as_ref().map(|alias| alias.as_str().into())),
        AnyOtherStateEventContentChange::RoomGuestAccess(StateEventContentChange::Original {
            content,
            ..
        }) => StateChange::Guests(content.guest_access == GuestAccess::CanJoin),
        AnyOtherStateEventContentChange::RoomServerAcl(_) => StateChange::ServerAccess,
        AnyOtherStateEventContentChange::RoomTombstone(_) => StateChange::Replaced,
        _ => return None,
    })
}
