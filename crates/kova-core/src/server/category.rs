use std::sync::Arc;

use matrix_sdk::{
    Client, Room,
    deserialized_responses::SyncOrStrippedState,
    ruma::{
        RoomId, UserId,
        events::{
            StateEventType, StaticEventContent, SyncStateEvent,
            space::{child::SpaceChildEventContent, parent::SpaceParentEventContent},
        },
    },
};
use serde_json::json;

use crate::Error;

use super::{
    joined_room, order,
    structure::{Child, Walk, find_parent, parse_order},
};

pub(super) struct Parent {
    pub room: Room,
    pub children: Vec<Child>,
}

pub(super) async fn move_to_parent(
    client: &Client,
    space_id: &str,
    room_id: &RoomId,
    from: Parent,
    target: &str,
    before: Option<Arc<str>>,
) -> Result<(), Error> {
    let action = "move the room to another category";
    let child = from
        .children
        .iter()
        .find(|child| child.id == room_id)
        .expect("parent holds the channel");
    if child.is_space && is_inside(client, room_id, target, action).await? {
        return Err(Error::Refused {
            action,
            reason: "A category can't be moved into itself.",
        });
    }
    let (new_parent, new_children) = match &before {
        Some(sibling) => {
            let sibling =
                RoomId::parse(&**sibling).map_err(|error| Error::matrix(action)(&error))?;
            find_parent(client, space_id, &sibling, action).await?
        }
        None => {
            let mut walk = Walk::new(joined_room(client, space_id, action)?);
            loop {
                let found = walk.next(client).await.ok_or_else(|| {
                    Error::text(action, format!("{target} is not a category of this space"))
                })?;
                let (category, children) = found?;
                if category.room_id() == target {
                    break (category, children);
                }
            }
        }
    };
    if new_parent.room_id() == from.room.room_id() {
        return Ok(());
    }
    let user_id = client
        .user_id()
        .ok_or_else(|| Error::text(action, "not logged in"))?;
    for parent in [&from.room, &new_parent] {
        let allowed = parent
            .power_levels()
            .await
            .is_ok_and(|levels| levels.user_can_send_state(user_id, StateEventType::SpaceChild));
        if !allowed {
            return Err(Error::Refused {
                action,
                reason: "You need permission to manage rooms in both categories.",
            });
        }
    }
    let siblings: Vec<&Child> = new_children
        .iter()
        .filter(|sibling| sibling.is_space == child.is_space)
        .collect();
    let position = before
        .and_then(|sibling| {
            siblings
                .iter()
                .position(|child| child.id.as_str() == &*sibling)
        })
        .unwrap_or(siblings.len());
    let orders: Vec<Option<&str>> = siblings.iter().map(|child| child.order()).collect();
    let (key, writes) = order::insert(&orders, position);
    for (index, key) in writes {
        let sibling = siblings[index];
        let mut content = sibling.content.clone();
        content.order = Some(parse_order(&key, action)?);
        new_parent
            .send_state_event_for_key(&sibling.id, content)
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
    }
    let mut content = child.content.clone();
    content.order = key.map(|key| parse_order(&key, action)).transpose()?;
    new_parent
        .send_state_event_for_key(room_id, content)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    from.room
        .send_state_event_raw(SpaceChildEventContent::TYPE, room_id.as_str(), json!({}))
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    if let Some(room) = client.get_room(room_id) {
        update_parent_link(&room, from.room.room_id(), &new_parent, user_id).await;
    }
    Ok(())
}

async fn is_inside(
    client: &Client,
    category: &RoomId,
    target: &str,
    action: &'static str,
) -> Result<bool, Error> {
    let mut walk = Walk::new(joined_room(client, category.as_str(), action)?);
    while let Some(found) = walk.next(client).await {
        let (space, children) = found?;
        if space.room_id() == target || children.iter().any(|child| child.id == target) {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn update_parent_link(room: &Room, old: &RoomId, new: &Room, user_id: &UserId) {
    let allowed = room
        .power_levels()
        .await
        .is_ok_and(|levels| levels.user_can_send_state(user_id, StateEventType::SpaceParent));
    if !allowed {
        return;
    }
    let previous = room
        .get_state_event_static_for_key::<SpaceParentEventContent, _>(old)
        .await
        .ok()
        .flatten()
        .and_then(|raw| raw.deserialize().ok());
    let canonical = match previous {
        Some(SyncOrStrippedState::Sync(SyncStateEvent::Original(event))) => {
            if !event.content.via.is_empty() {
                let _ = room
                    .send_state_event_raw(SpaceParentEventContent::TYPE, old.as_str(), json!({}))
                    .await;
            }
            event.content.canonical
        }
        _ => false,
    };
    let Ok(via) = new.route().await else {
        return;
    };
    let mut content = SpaceParentEventContent::new(via);
    content.canonical = canonical;
    let _ = room.send_state_event_for_key(new.room_id(), content).await;
}
