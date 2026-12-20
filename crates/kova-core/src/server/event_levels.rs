use std::sync::Arc;

use matrix_sdk::{Client, ruma::events::TimelineEventType};
use serde_json::{Value, json};

use crate::{Error, members};

use super::{
    edit::{self, Refusal},
    joined_room, power_levels,
};

const ACTION: &str = "change the permission";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventLevels {
    pub events: Vec<(Arc<str>, i64)>,
    pub messages: i64,
    pub state: i64,
    pub members: i64,
    pub own_level: i64,
    pub can_edit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelSlot {
    Event(Arc<str>),
    Messages,
    State,
    Members,
}

pub(super) async fn load(client: &Client, room_id: &str) -> Result<EventLevels, Error> {
    let room = joined_room(client, room_id, ACTION)?;
    let levels = power_levels(&room, ACTION).await?;
    let own = client.user_id().expect("session is logged in");
    Ok(EventLevels {
        events: levels
            .events
            .iter()
            .map(|(event_type, level)| (event_type.to_string().into(), (*level).into()))
            .collect(),
        messages: levels.events_default.into(),
        state: levels.state_default.into(),
        members: levels.users_default.into(),
        own_level: members::level(levels.for_user(own)),
        can_edit: edit::own_level(&levels, own).is_ok(),
    })
}

pub(super) async fn set(
    client: &Client,
    room_id: &str,
    slot: &LevelSlot,
    level: Option<i64>,
) -> Result<(), Error> {
    let room = joined_room(client, room_id, ACTION)?;
    let levels = power_levels(&room, ACTION).await?;
    let own = client.user_id().expect("session is logged in");
    let refused = |_: Refusal| Error::Refused {
        action: ACTION,
        reason: "Your own role is too low for that.",
    };
    let own_level = edit::own_level(&levels, own).map_err(refused)?;
    let current: i64 = match slot {
        LevelSlot::Event(event_type) => levels
            .events
            .get(&TimelineEventType::from(&**event_type))
            .copied()
            .map_or(i64::MIN, Into::into),
        LevelSlot::Messages => levels.events_default.into(),
        LevelSlot::State => levels.state_default.into(),
        LevelSlot::Members => levels.users_default.into(),
    };
    if current > own_level || level.is_some_and(|level| level > own_level) {
        return Err(refused(Refusal::LevelAboveYours));
    }
    let mut content = edit::content(client, &room, ACTION).await?;
    write(&mut content, slot, level);
    edit::send(&room, content, ACTION).await
}

fn write(content: &mut Value, slot: &LevelSlot, level: Option<i64>) {
    let (parent, key) = match slot {
        LevelSlot::Event(event_type) => {
            if !content["events"].is_object() {
                content["events"] = json!({});
            }
            (&mut content["events"], &**event_type)
        }
        LevelSlot::Messages => (content, "events_default"),
        LevelSlot::State => (content, "state_default"),
        LevelSlot::Members => (content, "users_default"),
    };
    match level {
        Some(level) => parent[key] = level.into(),
        None => {
            if let Some(entries) = parent.as_object_mut() {
                entries.remove(key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_event_type_is_set_or_dropped_without_touching_the_rest() {
        let mut content = json!({ "ban": 50 });
        let slot = LevelSlot::Event("m.reaction".into());
        write(&mut content, &slot, Some(10));
        assert_eq!(
            content,
            json!({ "ban": 50, "events": { "m.reaction": 10 } })
        );
        write(&mut content, &slot, None);
        assert_eq!(content, json!({ "ban": 50, "events": {} }));
        write(&mut content, &LevelSlot::Members, Some(5));
        assert_eq!(content["users_default"], 5);
    }
}
