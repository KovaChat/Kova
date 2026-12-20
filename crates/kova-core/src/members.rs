use std::{
    cmp::Reverse,
    sync::{Arc, Mutex},
};

use matrix_sdk::{
    Client, Room, RoomMemberships,
    ruma::{
        OwnedRoomId, RoomId,
        events::room::power_levels::{RoomPowerLevels, UserPowerLevel},
    },
};
use rustc_hash::FxHashSet;
use tokio::sync::mpsc::UnboundedSender;

use crate::one_line::member_name;
use crate::{
    Error, Event, avatar,
    event::{Member, MemberListing},
};

pub(crate) const MAX_LISTED: u64 = 1000;
const CREATOR_POWER_LEVEL: i64 = i64::MAX;

#[derive(Clone, Default)]
pub(crate) struct SyncedMembers(Arc<Mutex<FxHashSet<OwnedRoomId>>>);

impl SyncedMembers {
    pub fn contains(&self, room: &Room) -> bool {
        self.0
            .lock()
            .expect("synced members lock is not poisoned")
            .contains(room.room_id())
    }

    fn remove(&self, room: &Room) {
        self.0
            .lock()
            .expect("synced members lock is not poisoned")
            .remove(room.room_id());
    }

    pub fn insert(&self, room: &Room) {
        self.0
            .lock()
            .expect("synced members lock is not poisoned")
            .insert(room.room_id().to_owned());
    }
}

pub(crate) async fn load(
    client: &Client,
    room_id: Arc<str>,
    synced: &SyncedMembers,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let parsed =
        RoomId::parse(&*room_id).map_err(|error| Error::matrix("load the members")(&error))?;
    let room = client
        .get_room(&parsed)
        .ok_or_else(|| Error::text("load the members", format!("{room_id} is not a known room")))?;
    if synced.contains(&room) && is_outdated(&room).await {
        room.mark_members_missing();
        synced.remove(&room);
    }
    if !synced.contains(&room) {
        let listing = joined(client, &room).await?;
        if !listing.members.is_empty() {
            let _ = events.send(Event::Members {
                room_id: room_id.clone(),
                listing,
            });
        }
        room.sync_members()
            .await
            .map_err(|error| Error::matrix("load the members")(&error))?;
        synced.insert(&room);
    }
    let listing = joined(client, &room).await?;
    let _ = events.send(Event::Members { room_id, listing });
    Ok(())
}

async fn is_outdated(room: &Room) -> bool {
    let known = room.joined_user_ids().await.map_or(0, |users| users.len());
    known as u64 != room.joined_members_count()
}

async fn joined(client: &Client, room: &Room) -> Result<MemberListing, Error> {
    let own_user = client.user_id().expect("session is logged in");
    let all = room.joined_members_count() <= MAX_LISTED;
    let power_levels = room.power_levels().await.ok();
    let allowed =
        |check: &dyn Fn(&RoomPowerLevels) -> bool| power_levels.as_ref().is_some_and(check);
    let mut members: Vec<Member> = room
        .members_no_sync(RoomMemberships::JOIN)
        .await
        .map_err(|error| Error::matrix("load the members")(&error))?
        .into_iter()
        .filter(|member| all || level(member.power_level()) > 0)
        .map(|member| Member {
            user_id: member.user_id().as_str().into(),
            name: member_name(&member),
            avatar: avatar::media_ref(member.avatar_url()),
            power_level: level(member.power_level()),
            can_kick: member.user_id() != own_user
                && allowed(&|levels| levels.user_can_kick_user(own_user, member.user_id())),
            can_ban: member.user_id() != own_user
                && allowed(&|levels| levels.user_can_ban_user(own_user, member.user_id())),
        })
        .collect();
    sort(&mut members);
    let total = if all {
        members.len() as u64
    } else {
        room.joined_members_count()
    };
    let outranks_everyone = allowed(&|levels| level(levels.for_user(own_user)) > 0);
    Ok(MemberListing {
        members,
        total,
        can_redact: allowed(&|levels| levels.user_can_redact_event_of_other(own_user)),
        can_mention_room: allowed(&|levels| levels.user_can_trigger_room_notification(own_user)),
        can_kick_others: outranks_everyone && allowed(&|levels| levels.user_can_kick(own_user)),
        can_ban_others: outranks_everyone && allowed(&|levels| levels.user_can_ban(own_user)),
    })
}

pub(crate) fn level(level: UserPowerLevel) -> i64 {
    match level {
        UserPowerLevel::Infinite => CREATOR_POWER_LEVEL,
        UserPowerLevel::Int(level) => level.into(),
        _ => 0,
    }
}

fn sort(members: &mut [Member]) {
    members.sort_by_cached_key(|member| (Reverse(member.power_level), member.name.to_lowercase()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(name: &str, power_level: i64) -> Member {
        Member {
            user_id: name.into(),
            name: name.into(),
            avatar: None,
            power_level,
            can_kick: false,
            can_ban: false,
        }
    }

    #[test]
    fn members_sort_by_power_then_name() {
        let mut members = [member("bob", 0), member("Carol", 100), member("alice", 0)];
        sort(&mut members);
        let names: Vec<&str> = members.iter().map(|member| &*member.name).collect();
        assert_eq!(names, vec!["Carol", "alice", "bob"]);
    }
}
