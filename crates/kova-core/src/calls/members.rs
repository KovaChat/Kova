use std::{sync::Arc, time::Duration};

use kova_platform::time::Instant;
use matrix_sdk::{
    Room, RoomMemberships,
    deserialized_responses::RawAnySyncOrStrippedState,
    ruma::{OwnedRoomId, OwnedUserId, UserId, events::StateEventType},
};
use matrix_sdk_ui::room_list_service::RoomListItem;
use rustc_hash::FxHashMap;

use super::{
    membership::{
        Announced, MemberEvent, Membership, STICKY_MEMBER_EVENT_TYPE, StickyMemberEvent,
        livekit_identity, member_id,
    },
    state::{CallMember, LiveMember},
};
use crate::one_line::member_name;
use crate::{MediaRef, avatar, clock::now_ms};

pub(crate) async fn members_by_room(
    rooms: &[&RoomListItem],
) -> FxHashMap<OwnedRoomId, Vec<CallMember>> {
    let mut members = FxHashMap::default();
    for room in rooms {
        let in_call = call_members(room).await;
        if !in_call.is_empty() {
            members.insert(room.room_id().to_owned(), in_call);
        }
    }
    members
}

// Nothing changes in a room when the membership of somebody who vanished runs out.
pub(crate) struct Expiries(FxHashMap<OwnedRoomId, Instant>);

impl Expiries {
    pub fn new() -> Self {
        Self(FxHashMap::default())
    }

    pub async fn follow(&mut self, rooms: &[&RoomListItem]) {
        for room in rooms {
            match next_expiry(&announced(room).await) {
                Some(left) => {
                    let expiry = Instant::now() + left;
                    self.0.insert(room.room_id().to_owned(), expiry);
                }
                None => {
                    self.0.remove(room.room_id());
                }
            }
        }
    }

    pub async fn next(&mut self) {
        let Some(next) = self.0.values().min().copied() else {
            return std::future::pending().await;
        };
        kova_platform::time::sleep_until(next).await;
        self.0.retain(|_, expiry| *expiry > next);
    }
}

async fn call_members(room: &Room) -> Vec<CallMember> {
    let mut members: Vec<CallMember> = Vec::new();
    let sticky = announced_sticky(room)
        .filter_map(|member| OwnedUserId::try_from(member.membership.user_id).ok());
    for user_id in room
        .active_room_call_participants()
        .into_iter()
        .chain(sticky)
    {
        if members.iter().all(|member| *member.user_id != *user_id) {
            let (name, avatar) = profile(room, &user_id).await;
            members.push(CallMember {
                user_id: user_id.as_str().into(),
                name,
                avatar,
            });
        }
    }
    members
}

pub(crate) async fn memberships(room: &Room) -> Vec<Membership> {
    memberships_of(&announced(room).await)
}

pub(crate) fn memberships_of(announced: &[Announced]) -> Vec<Membership> {
    announced
        .iter()
        .map(|member| member.membership.clone())
        .collect()
}

pub(crate) async fn announced(room: &Room) -> Vec<Announced> {
    let now = now_ms();
    let mut announced: Vec<Announced> = room
        .get_state_events(StateEventType::CallMember)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|event| match event {
            RawAnySyncOrStrippedState::Sync(raw) => raw
                .deserialize_as_unchecked::<MemberEvent>()
                .ok()
                .and_then(|event| event.into_announced(now)),
            RawAnySyncOrStrippedState::Stripped(_) => None,
        })
        .chain(announced_sticky(room))
        .collect();
    announced.sort_unstable_by(|one, other| one.membership.cmp(&other.membership));
    announced
}

// When the next member disappears because nothing renewed the membership.
pub(crate) fn next_expiry(announced: &[Announced]) -> Option<Duration> {
    let expiry = announced
        .iter()
        .filter_map(|member| member.expires_ms)
        .min()?;
    Some(Duration::from_millis(expiry.saturating_sub(now_ms())))
}

fn announced_sticky(room: &Room) -> impl Iterator<Item = Announced> {
    room.sticky_events()
        .live()
        .into_iter()
        .filter(|event| event.key.event_type.to_string() == STICKY_MEMBER_EVENT_TYPE)
        .filter_map(|event| {
            event
                .raw()
                .deserialize_as_unchecked::<StickyMemberEvent>()
                .ok()?
                .into_announced()
        })
}

pub(crate) async fn members_by_identity(
    room: &Room,
    memberships: &[Membership],
) -> FxHashMap<String, LiveMember> {
    let mut members = FxHashMap::default();
    let client = room.client();
    if let (Some(user_id), Some(device_id)) = (client.user_id(), client.device_id()) {
        members.insert(
            livekit_identity(
                user_id.as_str(),
                &member_id(user_id.as_str(), device_id.as_str()),
            ),
            live_member(room, user_id).await,
        );
    }
    for membership in memberships {
        let Ok(user_id) = UserId::parse(&membership.user_id) else {
            continue;
        };
        members.insert(membership.identity(), live_member(room, &user_id).await);
    }
    members
}

pub(super) async fn live_member(room: &Room, user_id: &UserId) -> LiveMember {
    let (name, avatar) = profile(room, user_id).await;
    LiveMember {
        user_id: user_id.as_str().into(),
        name,
        avatar,
    }
}

async fn profile(room: &Room, user_id: &UserId) -> (Arc<str>, Option<MediaRef>) {
    match room.get_member_no_sync(user_id).await {
        Ok(Some(member)) => (member_name(&member), avatar::media_ref(member.avatar_url())),
        _ => (user_id.localpart().into(), None),
    }
}

pub(super) async fn other_member(room: &Room) -> Option<OwnedUserId> {
    room.members_no_sync(RoomMemberships::ACTIVE)
        .await
        .ok()?
        .into_iter()
        .map(|member| member.user_id().to_owned())
        .find(|user_id| user_id != room.own_user_id())
}
