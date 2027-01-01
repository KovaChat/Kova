use std::time::Duration;

use matrix_sdk::{
    BaseRoom, Room, RoomDisplayName, RoomHero, RoomMemberships, RoomState,
    deserialized_responses::MemberEvent,
    ruma::{
        OwnedMxcUri, OwnedRoomId, OwnedUserId,
        events::{direct::DirectEventContent, room::name::RoomNameEventContent},
    },
};
use matrix_sdk_ui::room_list_service::RoomListItem;
use rustc_hash::FxHashSet;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::{Error, one_line::member_name, sync::Reachable};

const LOAD_ACTION: &str = "load the members";
const PAIR: u64 = 2;
const RETRY_DELAY: Duration = Duration::from_secs(60);
const NAMED_PEOPLE: usize = 5;

pub(super) struct Others {
    pub name: RoomDisplayName,
    pub avatar: Option<OwnedMxcUri>,
    pub only_ids: bool,
}

pub(super) struct Settler {
    checked: FxHashSet<OwnedRoomId>,
    queued: FxHashSet<OwnedRoomId>,
    rooms: UnboundedSender<Room>,
}

impl Settler {
    pub fn start(reachable: Reachable) -> Self {
        let (rooms, receiver) = mpsc::unbounded_channel();
        kova_platform::task::spawn(settle(receiver, reachable));
        Self {
            checked: FxHashSet::default(),
            queued: FxHashSet::default(),
            rooms,
        }
    }

    pub async fn check(&mut self, room: &RoomListItem, strangers: bool) {
        let state_is_known = room.creators().is_some() && room.active_members_count() > 0;
        if room.state() != RoomState::Joined
            || room.is_space()
            || !state_is_known
            || (room.direct_targets_length() > 0 && !strangers)
            || self.queued.contains(room.room_id())
        {
            return;
        }
        let wanted = strangers
            || is_unnamed_pair(room).await
            || (self.checked.insert(room.room_id().to_owned())
                && started_for_me_directly(room).await);
        if wanted {
            self.queued.insert(room.room_id().to_owned());
            let _ = self.rooms.send(Room::clone(room));
        }
    }
}

async fn settle(mut rooms: UnboundedReceiver<Room>, mut reachable: Reachable) {
    while let Some(room) = rooms.recv().await {
        loop {
            if reachable.wait().await.is_none() {
                return;
            }
            match room.sync_members().await {
                Err(error) if Error::matrix(LOAD_ACTION)(&error).is_unreachable() => {
                    kova_platform::time::sleep(RETRY_DELAY).await;
                }
                _ => break,
            }
        }
        if room.direct_targets_length() == 0 && is_direct(&room).await {
            let _ = mark(&room).await;
        }
    }
}

pub(crate) async fn mark(room: &Room) -> matrix_sdk::Result<()> {
    let own = room.own_user_id();
    let others: Vec<OwnedUserId> = room
        .members(RoomMemberships::ACTIVE)
        .await?
        .iter()
        .map(|member| member.user_id().to_owned())
        .filter(|user_id| user_id != own)
        .collect();
    let account = room.client().account();
    let known = match account
        .fetch_account_data_static::<DirectEventContent>()
        .await?
    {
        Some(content) => content.deserialize()?,
        None => DirectEventContent::default(),
    };
    if others.is_empty() || known.values().flatten().any(|id| id == room.room_id()) {
        return Ok(());
    }
    account.mark_as_dm(room.room_id(), &others).await
}

async fn is_direct(room: &Room) -> bool {
    if started_for_me_directly(room).await {
        return true;
    }
    is_unnamed_pair(room).await
        && room
            .members_no_sync(RoomMemberships::ACTIVE)
            .await
            .unwrap_or_default()
            .iter()
            .any(|member| started_directly(member.event().as_ref()))
}

async fn is_unnamed_pair(room: &Room) -> bool {
    room.active_members_count() == PAIR
        && matches!(
            room.get_state_event_static::<RoomNameEventContent>().await,
            Ok(None)
        )
}

async fn started_for_me_directly(room: &Room) -> bool {
    matches!(
        room.get_member_no_sync(room.own_user_id()).await,
        Ok(Some(member)) if started_directly(member.event().as_ref())
    )
}

fn started_directly(event: &MemberEvent) -> bool {
    let MemberEvent::Sync(event) = event else {
        return false;
    };
    event.as_original().is_some_and(|event| {
        let before = event.prev_content().and_then(|content| content.is_direct);
        event.content.is_direct == Some(true) || before == Some(true)
    })
}

pub(super) fn lacks_names(room: &Room) -> bool {
    room.state() == RoomState::Joined
        && room.active_members_count() > 1
        && room.name().is_none_or(|name| name.trim().is_empty())
        && room.canonical_alias().is_none()
        && room
            .clone_info()
            .heroes()
            .iter()
            .all(|hero| hero.display_name.is_none())
}

pub(super) async fn others(room: &Room) -> Option<Others> {
    let own = room.own_user_id();
    let service = room.service_members().unwrap_or_default();
    let hidden = |user_id: &OwnedUserId| user_id == own || service.contains(user_id);
    let mut people: Vec<RoomHero> = room
        .members_no_sync(RoomMemberships::ACTIVE)
        .await
        .ok()?
        .iter()
        .map(|member| RoomHero {
            user_id: member.user_id().to_owned(),
            display_name: Some(member_name(member).to_string()),
            avatar_url: member.avatar_url().map(ToOwned::to_owned),
        })
        .collect();
    people.retain(|person| !hidden(&person.user_id));
    let only_ids = people.is_empty();
    if only_ids {
        let heroes = room.clone_info().heroes().to_vec();
        let targets = room.direct_targets();
        let users = heroes.into_iter().map(|hero| hero.user_id).chain(
            targets
                .iter()
                .filter_map(|target| target.as_user_id().map(ToOwned::to_owned)),
        );
        people = users
            .filter(|user_id| !hidden(user_id))
            .map(|user_id| RoomHero {
                display_name: Some(user_id.to_string()),
                user_id,
                avatar_url: None,
            })
            .collect();
    }
    if people.is_empty() {
        return None;
    }
    people.sort_by(|left, right| left.user_id.cmp(&right.user_id));
    people.dedup_by(|left, right| left.user_id == right.user_id);
    people.truncate(NAMED_PEOPLE);
    let avatar = match people.as_slice() {
        [only] => only.avatar_url.clone(),
        _ => None,
    };
    let count = room
        .active_members_count()
        .saturating_sub(service.len() as u64);
    Some(Others {
        name: BaseRoom::compute_display_name_with_fields(None, None, people, count),
        avatar,
        only_ids,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn event(content: Value, previous: Value) -> MemberEvent {
        let event = json!({
            "type": "m.room.member",
            "event_id": "$1",
            "sender": "@bob:x.org",
            "state_key": "@bob:x.org",
            "origin_server_ts": 1,
            "content": content,
            "unsigned": { "prev_content": previous },
        });
        MemberEvent::Sync(serde_json::from_value(event).unwrap())
    }

    #[test]
    fn only_rooms_started_as_direct_messages_carry_the_flag() {
        let invite = json!({ "membership": "invite", "is_direct": true });
        let join = json!({ "membership": "join" });
        assert!(started_directly(&event(invite.clone(), Value::Null)));
        assert!(started_directly(&event(join.clone(), invite)));
        assert!(!started_directly(&event(
            join.clone(),
            json!({ "membership": "invite" })
        )));
        assert!(!started_directly(&event(join, Value::Null)));
    }
}
