use std::{collections::BTreeMap, sync::Arc};

use matrix_sdk::{
    Client, Room,
    deserialized_responses::SyncOrStrippedState,
    ruma::{
        OwnedRoomId, RoomId, UserId,
        events::{
            SyncStateEvent, room::power_levels::RoomPowerLevels,
            space::parent::SpaceParentEventContent,
        },
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use rustc_hash::FxHashSet;
use serde_json::Value;

use crate::Error;
use crate::one_line::room_name;

use super::{
    Permission,
    edit::{self, Refusal},
    joined_room, power_levels,
};

const LOAD_ACTION: &str = "load the roles";
const APPLY_ACTION: &str = "change the roles";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpaceChange {
    Permission { permission: Permission, level: i64 },
    Person { user_id: Arc<str>, level: i64 },
}

#[derive(Debug)]
pub struct SpaceReport {
    pub change: SpaceChange,
    pub changed: usize,
    pub unchanged: usize,
    pub left_out: Vec<LeftOut>,
    pub now: Option<SpacePermission>,
}

#[derive(Debug)]
pub struct LeftOut {
    pub room_id: Arc<str>,
    pub name: Arc<str>,
    pub reason: LeftOutReason,
}

#[derive(Debug)]
pub enum LeftOutReason {
    NoPermission,
    LevelAboveYours,
    TargetOutranksYou,
    YourOwnLevel,
    AlsoInSpace(Arc<str>),
    Failed(Error),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpacePermission {
    pub permission: Permission,
    pub level: Option<i64>,
    pub levels: Vec<(i64, usize)>,
}

impl SpacePermission {
    fn new(permission: Permission, levels: impl IntoIterator<Item = i64>) -> Self {
        let mut counts = BTreeMap::new();
        for level in levels {
            *counts.entry(level).or_insert(0) += 1;
        }
        Self {
            permission,
            level: counts.keys().next().copied().filter(|_| counts.len() == 1),
            levels: counts.into_iter().collect(),
        }
    }
}

enum Outcome {
    Changed,
    Unchanged,
    LeftOut(LeftOutReason),
}

pub(super) async fn load(
    client: &Client,
    spaces: &SpaceService,
    space_id: &str,
) -> Result<Vec<SpacePermission>, Error> {
    let space = joined_room(client, space_id, LOAD_ACTION)?;
    let mut rooms = Vec::new();
    for room in space_rooms(client, spaces, &space).await {
        let levels = power_levels(&room, LOAD_ACTION).await?;
        rooms.push((room.is_space(), levels));
    }
    Ok(Permission::ALL
        .into_iter()
        .map(|permission| {
            let levels = rooms
                .iter()
                .filter(|(is_space, _)| permission.applies_to(*is_space))
                .map(|(_, levels)| permission.read(levels));
            SpacePermission::new(permission, levels)
        })
        .collect())
}

pub(super) async fn apply(
    client: &Client,
    spaces: &SpaceService,
    space_id: &str,
    change: SpaceChange,
) -> Result<SpaceReport, Error> {
    let space = joined_room(client, space_id, APPLY_ACTION)?;
    let target = match &change {
        SpaceChange::Person { user_id, .. } => {
            Some(UserId::parse(&**user_id).map_err(|error| Error::matrix(APPLY_ACTION)(&error))?)
        }
        SpaceChange::Permission { .. } => None,
    };
    let rooms = space_rooms(client, spaces, &space).await;
    let inside: FxHashSet<OwnedRoomId> =
        rooms.iter().map(|room| room.room_id().to_owned()).collect();
    let above = spaces.joined_ancestors_of(space.room_id()).await;
    let mut report = SpaceReport {
        changed: 0,
        unchanged: 0,
        left_out: Vec::new(),
        now: None,
        change,
    };
    let mut now = Vec::new();
    for room in rooms {
        if let SpaceChange::Permission { permission, .. } = &report.change
            && !permission.applies_to(room.is_space())
        {
            continue;
        }
        let before = power_levels(&room, APPLY_ACTION).await;
        let outcome = match (
            &before,
            outside_space(client, spaces, &room, &inside, &above).await,
        ) {
            (_, Some(name)) => Outcome::LeftOut(LeftOutReason::AlsoInSpace(name)),
            (Ok(levels), None) => {
                apply_to_room(client, &room, levels, &report.change, target.as_deref()).await
            }
            (Err(_), None) => Outcome::LeftOut(LeftOutReason::NoPermission),
        };
        if let (SpaceChange::Permission { permission, level }, Ok(levels)) =
            (&report.change, &before)
        {
            now.push(match outcome {
                Outcome::LeftOut(_) => permission.read(levels),
                _ => *level,
            });
        }
        match outcome {
            Outcome::Changed => report.changed += 1,
            Outcome::Unchanged => report.unchanged += 1,
            Outcome::LeftOut(reason) => report.left_out.push(LeftOut {
                room_id: room.room_id().as_str().into(),
                name: name(&room),
                reason,
            }),
        }
    }
    if let SpaceChange::Permission { permission, .. } = report.change {
        report.now = Some(SpacePermission::new(permission, now));
    }
    Ok(report)
}

async fn apply_to_room(
    client: &Client,
    room: &Room,
    levels: &RoomPowerLevels,
    change: &SpaceChange,
    target: Option<&UserId>,
) -> Outcome {
    let own = client.user_id().expect("session is logged in");
    let edited = |content: &mut Value| match (change, target) {
        (SpaceChange::Permission { permission, level }, _) => {
            edit::permission(levels, own, *permission, *level, content)
        }
        (SpaceChange::Person { level, .. }, Some(target)) => {
            edit::person(levels, own, target, *level, content)
        }
        (SpaceChange::Person { .. }, None) => Ok(false),
    };
    match edited(&mut Value::Object(Default::default())) {
        Ok(true) => {}
        Ok(false) => return Outcome::Unchanged,
        Err(refusal) => return Outcome::LeftOut(refusal.into()),
    }
    let mut content = match edit::content(client, room, APPLY_ACTION).await {
        Ok(content) => content,
        Err(error) => return Outcome::LeftOut(LeftOutReason::Failed(error)),
    };
    if let Err(refusal) = edited(&mut content) {
        return Outcome::LeftOut(refusal.into());
    }
    match edit::send(room, content, APPLY_ACTION).await {
        Ok(()) => Outcome::Changed,
        Err(error) => Outcome::LeftOut(LeftOutReason::Failed(error)),
    }
}

impl From<Refusal> for LeftOutReason {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NoPermission => Self::NoPermission,
            Refusal::LevelAboveYours => Self::LevelAboveYours,
            Refusal::TargetOutranksYou => Self::TargetOutranksYou,
            Refusal::YourOwnLevel => Self::YourOwnLevel,
        }
    }
}

async fn space_rooms(client: &Client, spaces: &SpaceService, space: &Room) -> Vec<Room> {
    let mut rooms = vec![space.clone()];
    for room in client.joined_rooms() {
        if spaces
            .joined_ancestors_of(room.room_id())
            .await
            .iter()
            .any(|ancestor| ancestor == space.room_id())
        {
            rooms.push(room);
        }
    }
    rooms
}

async fn outside_space(
    client: &Client,
    spaces: &SpaceService,
    room: &Room,
    inside: &FxHashSet<OwnedRoomId>,
    above: &[OwnedRoomId],
) -> Option<Arc<str>> {
    let outside = |id: &RoomId| !inside.contains(id) && !above.iter().any(|space| space == id);
    let joined = spaces.joined_ancestors_of(room.room_id()).await;
    let claimed = room
        .get_state_events_static::<SpaceParentEventContent>()
        .await
        .unwrap_or_default()
        .iter()
        .filter_map(|raw| match raw.deserialize().ok()? {
            SyncOrStrippedState::Sync(SyncStateEvent::Original(event)) => Some(event),
            _ => None,
        })
        .filter(|event| !event.content.via.is_empty())
        .map(|event| event.state_key)
        .collect::<Vec<_>>();
    joined
        .into_iter()
        .chain(claimed)
        .find(|id| outside(id))
        .map(|id| {
            client
                .get_room(&id)
                .map_or_else(|| id.as_str().into(), |room| name(&room))
        })
}

fn name(room: &Room) -> Arc<str> {
    room_name(room)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_permission_has_one_level_only_when_every_room_agrees() {
        let same = SpacePermission::new(Permission::Ban, [50, 50]);
        assert_eq!((same.level, same.levels), (Some(50), vec![(50, 2)]));
        let mixed = SpacePermission::new(Permission::Ban, [50, 100, 50]);
        assert_eq!((mixed.level, mixed.levels), (None, vec![(50, 2), (100, 1)]));
        assert_eq!(SpacePermission::new(Permission::Ban, []).level, None);
    }
}
