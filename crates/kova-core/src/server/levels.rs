use std::sync::Arc;

use matrix_sdk::{
    Client, Room, RoomState,
    ruma::{
        UserId,
        events::{StateEventType, TimelineEventType, room::power_levels::RoomPowerLevels},
        room_version_rules::AuthorizationRules,
    },
};

use crate::{Error, members};

use super::{CALL_MEMBER_EVENT, edit, joined_room, roles, structure};

const REPAIR_ACTION: &str = "repair the permissions";
const CALLS_ACTION: &str = "allow calls";
const ADMIN_LEVEL: i64 = 100;
const CREATOR_LEVEL: i64 = 150;
const TOMBSTONE: &str = "m.room.tombstone";

pub(super) const ADMIN_EVENTS: [&str; 5] = [
    "m.room.power_levels",
    "m.room.history_visibility",
    "m.room.encryption",
    "m.room.server_acl",
    TOMBSTONE,
];

pub(super) fn admin_level(event_type: &str, rules: &AuthorizationRules) -> i64 {
    if event_type == TOMBSTONE && rules.explicitly_privilege_room_creators {
        CREATOR_LEVEL
    } else {
        ADMIN_LEVEL
    }
}

pub(super) async fn weak_rooms(client: &Client, room: &Room) -> Vec<Arc<str>> {
    rooms_with(client, room, |_, levels, own| {
        !missing(levels, own).is_empty()
    })
    .await
}

pub(super) async fn rooms_without_calls(client: &Client, room: &Room) -> Vec<Arc<str>> {
    if client.supports_sticky_events().await.unwrap_or(true) {
        return Vec::new();
    }
    rooms_with(client, room, |room, levels, own| {
        !room.is_space() && calls_are_closed(levels, own)
    })
    .await
}

fn calls_are_closed(levels: &RoomPowerLevels, own: &UserId) -> bool {
    levels.user_can_send_state(own, StateEventType::RoomPowerLevels)
        && levels.events_default <= levels.users_default
        && levels.for_state(StateEventType::CallMember) > levels.users_default
}

async fn rooms_with(
    client: &Client,
    room: &Room,
    found: impl Fn(&Room, &RoomPowerLevels, &UserId) -> bool,
) -> Vec<Arc<str>> {
    let mut rooms = vec![room.clone()];
    if room.is_space() {
        rooms.extend(structure::server_rooms(client, room).await);
    }
    let own = client.user_id().expect("session is logged in");
    let mut matching = Vec::new();
    for room in rooms {
        if room.state() == RoomState::Joined
            && let Ok(levels) = room.power_levels().await
            && found(&room, &levels, own)
        {
            matching.push(Arc::from(room.room_id().as_str()));
        }
    }
    matching
}

pub(super) async fn allow_calls(client: &Client, room_ids: &[Arc<str>]) -> Result<(), Error> {
    for room_id in room_ids {
        let room = joined_room(client, room_id, CALLS_ACTION)?;
        let levels = roles::power_levels(&room, CALLS_ACTION).await?;
        let mut content = edit::content(client, &room, CALLS_ACTION).await?;
        content["events"][CALL_MEMBER_EVENT] = i64::from(levels.users_default).into();
        edit::send(&room, content, CALLS_ACTION).await?;
    }
    Ok(())
}

pub(super) async fn repair(client: &Client, room_ids: &[Arc<str>]) -> Result<(), Error> {
    let own = client.user_id().expect("session is logged in");
    for room_id in room_ids {
        let room = joined_room(client, room_id, REPAIR_ACTION)?;
        let levels = roles::power_levels(&room, REPAIR_ACTION).await?;
        let missing = missing(&levels, own);
        if missing.is_empty() {
            continue;
        }
        let own_level = members::level(levels.for_user(own));
        let rules = room.clone_info().room_version_rules_or_default();
        let mut content = edit::content(client, &room, REPAIR_ACTION).await?;
        for event_type in missing {
            let level = admin_level(event_type, &rules.authorization).min(own_level);
            content["events"][event_type] = level.into();
        }
        edit::send(&room, content, REPAIR_ACTION).await?;
    }
    Ok(())
}

fn missing(levels: &RoomPowerLevels, own: &UserId) -> Vec<&'static str> {
    let admin = members::level(levels.for_user(own)) >= ADMIN_LEVEL
        && levels.user_can_send_state(own, StateEventType::RoomPowerLevels);
    if !admin || i64::from(levels.state_default) >= ADMIN_LEVEL {
        return Vec::new();
    }
    ADMIN_EVENTS
        .into_iter()
        .filter(|event_type| {
            !levels
                .events
                .contains_key(&TimelineEventType::from(*event_type))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{Int, int, user_id};

    use super::*;

    fn levels(own: i64) -> RoomPowerLevels {
        let rules = AuthorizationRules::V11;
        let mut levels = RoomPowerLevels::new(
            matrix_sdk::ruma::events::room::power_levels::RoomPowerLevelsSource::None,
            &rules,
            Vec::new(),
        );
        levels.state_default = int!(50);
        levels.events.clear();
        levels.users.insert(
            user_id!("@alice:localhost").to_owned(),
            Int::new(own).unwrap(),
        );
        levels
    }

    #[test]
    fn calls_are_closed_only_where_members_may_write_but_not_join_them() {
        let own = user_id!("@alice:localhost");
        let mut room = levels(100);
        assert!(calls_are_closed(&room, own));
        assert!(!calls_are_closed(&levels(0), own));
        room.events_default = int!(50);
        assert!(!calls_are_closed(&room, own));
        room.events_default = int!(0);
        room.events.insert(CALL_MEMBER_EVENT.into(), int!(0));
        assert!(!calls_are_closed(&room, own));
    }

    #[test]
    fn only_missing_admin_events_are_weak_and_only_for_admins() {
        let own = user_id!("@alice:localhost");
        let mut room = levels(100);
        assert_eq!(missing(&room, own), ADMIN_EVENTS);
        room.events.insert("m.room.encryption".into(), int!(50));
        assert!(!missing(&room, own).contains(&"m.room.encryption"));
        assert!(missing(&levels(50), own).is_empty());
        room.state_default = int!(100);
        assert!(missing(&room, own).is_empty());
    }
}
