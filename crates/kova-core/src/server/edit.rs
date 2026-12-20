use matrix_sdk::{
    Client, Room,
    ruma::{
        UserId,
        api::client::state::get_state_event_for_key,
        events::{StateEventType, room::power_levels::RoomPowerLevels},
    },
};
use serde_json::{Value, json};

use crate::{Error, members};

use super::Permission;

const POWER_LEVELS: &str = "m.room.power_levels";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    NoPermission,
    LevelAboveYours,
    TargetOutranksYou,
    YourOwnLevel,
}

pub(super) async fn content(
    client: &Client,
    room: &Room,
    action: &'static str,
) -> Result<Value, Error> {
    let request = get_state_event_for_key::v3::Request::new(
        room.room_id().to_owned(),
        StateEventType::RoomPowerLevels,
        String::new(),
    );
    let response = client
        .send(request)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    serde_json::from_str(response.event_or_content.get())
        .map_err(|error| Error::matrix(action)(&error))
}

pub(super) async fn send(room: &Room, content: Value, action: &'static str) -> Result<(), Error> {
    room.send_state_event_raw(POWER_LEVELS, "", content)
        .await
        .map(drop)
        .map_err(|error| Error::matrix(action)(&error))
}

pub(super) fn own_level(levels: &RoomPowerLevels, own: &UserId) -> Result<i64, Refusal> {
    if levels.user_can_send_state(own, StateEventType::RoomPowerLevels) {
        Ok(members::level(levels.for_user(own)))
    } else {
        Err(Refusal::NoPermission)
    }
}

pub(super) fn permission(
    levels: &RoomPowerLevels,
    own: &UserId,
    permission: Permission,
    level: i64,
    content: &mut Value,
) -> Result<bool, Refusal> {
    let own_level = own_level(levels, own)?;
    let keys = permission.keys(levels);
    let changes: Vec<_> = keys.into_iter().filter(|key| key.level != level).collect();
    if changes.iter().any(|key| key.level > own_level) || level > own_level {
        return Err(Refusal::LevelAboveYours);
    }
    for key in &changes {
        let parent = match key.group {
            Some(group) => {
                if !content[group].is_object() {
                    content[group] = json!({});
                }
                &mut content[group]
            }
            None => &mut *content,
        };
        parent[key.name] = level.into();
    }
    Ok(!changes.is_empty())
}

pub(super) fn person(
    levels: &RoomPowerLevels,
    own: &UserId,
    target: &UserId,
    level: i64,
    content: &mut Value,
) -> Result<bool, Refusal> {
    let own_level = own_level(levels, own)?;
    let current = members::level(levels.for_user(target));
    if current == level {
        return Ok(false);
    }
    if target == own {
        return Err(Refusal::YourOwnLevel);
    }
    if current >= own_level {
        return Err(Refusal::TargetOutranksYou);
    }
    if level > own_level {
        return Err(Refusal::LevelAboveYours);
    }
    if !content["users"].is_object() {
        content["users"] = json!({});
    }
    let users = content["users"].as_object_mut().expect("users is a map");
    if i64::from(levels.users_default) == level {
        users.remove(target.as_str());
    } else {
        users.insert(target.to_string(), level.into());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{
        Int, events::room::power_levels::RoomPowerLevelsSource,
        room_version_rules::AuthorizationRules, user_id,
    };

    use super::*;

    fn levels(own: i32) -> RoomPowerLevels {
        let mut levels = RoomPowerLevels::new(
            RoomPowerLevelsSource::None,
            &AuthorizationRules::V11,
            Vec::new(),
        );
        levels.users = [
            (user_id!("@me:x").to_owned(), Int::from(own)),
            (user_id!("@admin:x").to_owned(), Int::from(100)),
        ]
        .into();
        levels
    }

    #[test]
    fn a_permission_change_touches_only_its_own_value() {
        let mut content = json!({ "ban": 50, "historical": 100, "users": { "@me:x": 100 } });
        let me = user_id!("@me:x");
        let changed = permission(&levels(100), me, Permission::PinMessages, 0, &mut content);
        assert_eq!(changed, Ok(true));
        assert_eq!(
            content,
            json!({
                "ban": 50, "historical": 100, "users": { "@me:x": 100 },
                "events": { "m.room.pinned_events": 0 }
            })
        );
        let same = permission(&levels(100), me, Permission::Ban, 50, &mut content);
        assert_eq!(same, Ok(false));
    }

    #[test]
    fn nobody_is_moved_past_the_people_above_them() {
        let (me, admin, bob) = (user_id!("@me:x"), user_id!("@admin:x"), user_id!("@bob:x"));
        let mut content = json!({});
        let mut set = |own, target, level| person(&levels(own), me, target, level, &mut content);
        assert_eq!(set(40, bob, 10), Err(Refusal::NoPermission));
        assert_eq!(set(50, bob, 60), Err(Refusal::LevelAboveYours));
        assert_eq!(set(50, admin, 0), Err(Refusal::TargetOutranksYou));
        assert_eq!(set(100, admin, 0), Err(Refusal::TargetOutranksYou));
        assert_eq!(set(100, me, 50), Err(Refusal::YourOwnLevel));
        assert_eq!(set(100, bob, 0), Ok(false));
        assert_eq!(set(100, bob, 50), Ok(true));
        assert_eq!(content, json!({ "users": { "@bob:x": 50 } }));
        let same = permission(&levels(50), me, Permission::Ban, 100, &mut content);
        assert_eq!(same, Err(Refusal::LevelAboveYours));
    }
}
