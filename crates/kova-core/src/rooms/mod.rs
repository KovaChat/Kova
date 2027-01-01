mod direct;

use kova_platform::clock::Instant;
use std::{pin::pin, sync::Arc, time::Duration};

use futures_util::{Stream, StreamExt};
use matrix_sdk::{
    RoomDisplayName, RoomState,
    deserialized_responses::SyncOrStrippedState,
    ruma::{
        OwnedRoomId,
        events::room::history_visibility::HistoryVisibility,
        events::{SyncStateEvent, space::parent::SpaceParentEventContent, tag::TagName},
    },
};
use matrix_sdk_ui::{
    eyeball_im::VectorDiff,
    room_list_service::{
        RoomListItem, RoomListLoadingState, RoomListService, filters::new_filter_non_left,
    },
};
use rustc_hash::{FxHashMap, FxHashSet};
use tokio::sync::{
    Notify,
    broadcast::{self, error::RecvError},
    mpsc::UnboundedSender,
};

use crate::{
    CallMember, Error, Event, ListChange, MediaRef, ParentSpace, RoomPlace, RoomRights,
    RoomSummary, avatar, calls, inbox,
    media_previews::{self, Change},
    one_line::{UNNAMED_ROOM, one_line},
    rights,
    sync::Reachable,
    unread::{self, Missed, Unread},
};

pub(crate) use direct::mark as mark_direct;
use direct::{Others, Settler};

const ROOM_LIMIT: usize = 10_000;
const REMEMBER_INTERVAL: Duration = Duration::from_secs(60);
const EMPTY_ROOM: &str = "Empty room";

pub(crate) async fn forward(
    service: Arc<RoomListService>,
    reachable: Reachable,
    again: Arc<Notify>,
    events: UnboundedSender<Event>,
) {
    let list = match service.all_rooms().await {
        Ok(list) => list,
        Err(error) => {
            let _ = events.send(Event::Failed(Error::matrix("load the room list")(&error)));
            return;
        }
    };
    kova_platform::task::spawn(send_loaded(list.loading_state(), events.clone()));
    let (stream, controller) = list.entries_with_dynamic_adapters(ROOM_LIMIT);
    controller.set_filter(Box::new(new_filter_non_left()));
    let mut stream = pin!(stream);
    let mut settler = Settler::start(reachable);
    let mut elsewhere = None;
    let mut invites = FxHashMap::default();
    let mut expiries = calls::Expiries::new();
    let mut missed = None;
    let mut remembered = Instant::now();
    let mut previews = media_previews::current().map(|previews| previews.changes());
    loop {
        let diffs = tokio::select! {
            diffs = stream.next() => match diffs {
                Some(diffs) => diffs,
                None => return,
            },
            () = invite_pictures_changed(&mut previews) => {
                controller.set_filter(Box::new(new_filter_non_left()));
                continue;
            }
            () = expiries.next() => {
                controller.set_filter(Box::new(new_filter_non_left()));
                continue;
            }
            () = again.notified() => {
                controller.set_filter(Box::new(new_filter_non_left()));
                continue;
            }
        };
        let changed = changed_rooms(&diffs);
        let others = unnamed_rooms(&changed, &mut settler).await;
        let rights = own_rights(&changed).await;
        let calls = calls::members_by_room(&changed).await;
        expiries.follow(&changed).await;
        let moved = calls::find_elsewhere(&changed, &mut elsewhere).await;
        follow_invites(&changed, &mut invites).await;
        let parents = parent_spaces(&changed).await;
        let notices = notice_rooms(&changed).await;
        if missed.is_none()
            && let Some(room) = changed.iter().find(|room| unread::is_unknown(room))
        {
            missed = Some(unread::load_missed(&room.client()).await);
        }
        let client = changed.first().map(|room| room.client());
        let changes = diffs
            .into_iter()
            .map(|diff| {
                ListChange::from_diff(diff, |item| {
                    let details = Details {
                        calls: &calls,
                        invites: &invites,
                        parents: &parents,
                        notices: &notices,
                        others: &others,
                        rights: &rights,
                        missed: missed.as_ref(),
                    };
                    summary(item, &details)
                })
            })
            .collect();
        if remembered.elapsed() > REMEMBER_INTERVAL
            && let Some(client) = &client
        {
            remembered = Instant::now();
            inbox::remember_online(client).await;
        }
        if events.send(Event::Rooms(changes)).is_err() {
            return;
        }
        if let Some(moved) = moved {
            let _ = events.send(moved);
        }
    }
}

async fn invite_pictures_changed(changes: &mut Option<broadcast::Receiver<Change>>) {
    while let Some(receiver) = changes {
        match receiver.recv().await {
            Ok(Change::Invites) | Err(RecvError::Lagged(_)) => return,
            Ok(_) => {}
            Err(RecvError::Closed) => *changes = None,
        }
    }
    std::future::pending().await
}

async fn send_loaded(
    loading: impl Stream<Item = RoomListLoadingState>,
    events: UnboundedSender<Event>,
) {
    let mut loading = pin!(loading);
    while let Some(state) = loading.next().await {
        if matches!(state, RoomListLoadingState::Loaded { .. }) {
            let _ = events.send(Event::RoomsLoaded);
            return;
        }
    }
}

fn changed_rooms(diffs: &[VectorDiff<RoomListItem>]) -> Vec<&RoomListItem> {
    let mut rooms = Vec::new();
    for diff in diffs {
        match diff {
            VectorDiff::Append { values } | VectorDiff::Reset { values } => rooms.extend(values),
            VectorDiff::PushFront { value }
            | VectorDiff::PushBack { value }
            | VectorDiff::Insert { value, .. }
            | VectorDiff::Set { value, .. } => rooms.push(value),
            _ => {}
        }
    }
    rooms
}

async fn unnamed_rooms(
    rooms: &[&RoomListItem],
    settler: &mut Settler,
) -> FxHashMap<OwnedRoomId, Others> {
    let mut unnamed = FxHashMap::default();
    for room in rooms {
        let mut strangers = false;
        if direct::lacks_names(room) {
            let others = direct::others(room).await;
            strangers = others.as_ref().is_none_or(|others| others.only_ids);
            if let Some(others) = others {
                unnamed.insert(room.room_id().to_owned(), others);
            }
        }
        settler.check(room, strangers).await;
    }
    unnamed
}

async fn own_rights(rooms: &[&RoomListItem]) -> FxHashMap<OwnedRoomId, RoomRights> {
    let mut known = FxHashMap::default();
    let Some(first) = rooms.first() else {
        return known;
    };
    let sticky_calls = calls::may_be_sticky(&first.client()).await;
    for room in rooms {
        if let Some(rights) = rights::of(room, sticky_calls).await {
            known.insert(room.room_id().to_owned(), rights);
        }
    }
    known
}

struct Invite {
    from: Arc<str>,
    direct: bool,
}

async fn follow_invites(rooms: &[&RoomListItem], invites: &mut FxHashMap<OwnedRoomId, Invite>) {
    for room in rooms {
        if !invite_counts(room.state(), room.direct_targets_length()) {
            invites.remove(room.room_id());
        } else if room.state() == RoomState::Invited
            && let Ok(invite) = room.invite_details().await
        {
            invites.insert(
                room.room_id().to_owned(),
                Invite {
                    from: invite.inviter_id.as_str().into(),
                    direct: room.is_direct().await.unwrap_or(false),
                },
            );
        }
    }
}

fn invite_counts(state: RoomState, direct_targets: usize) -> bool {
    match state {
        RoomState::Invited => true,
        RoomState::Joined => direct_targets == 0,
        _ => false,
    }
}

async fn notice_rooms(rooms: &[&RoomListItem]) -> FxHashSet<OwnedRoomId> {
    let mut notices = FxHashSet::default();
    for room in rooms {
        if let Ok(Some(tags)) = room.tags().await
            && tags.contains_key(&TagName::ServerNotice)
        {
            notices.insert(room.room_id().to_owned());
        }
    }
    notices
}

async fn parent_spaces(rooms: &[&RoomListItem]) -> FxHashMap<OwnedRoomId, ParentSpace> {
    let mut parents = FxHashMap::default();
    for room in rooms {
        if room.is_space() || room.direct_targets_length() > 0 {
            continue;
        }
        let Ok(events) = room
            .get_state_events_static::<SpaceParentEventContent>()
            .await
        else {
            continue;
        };
        let mut found: Option<(ParentSpace, bool)> = None;
        for event in events.iter().filter_map(|raw| raw.deserialize().ok()) {
            let SyncOrStrippedState::Sync(SyncStateEvent::Original(event)) = event else {
                continue;
            };
            let content = event.content;
            if content.via.is_empty() || found.as_ref().is_some_and(|(_, canonical)| *canonical) {
                continue;
            }
            let parent = ParentSpace {
                id: event.state_key.as_str().into(),
                via: content
                    .via
                    .iter()
                    .map(|server| server.as_str().into())
                    .collect(),
            };
            found = Some((parent, content.canonical));
        }
        if let Some((parent, _)) = found {
            parents.insert(room.room_id().to_owned(), parent);
        }
    }
    parents
}

struct Details<'a> {
    calls: &'a FxHashMap<OwnedRoomId, Vec<CallMember>>,
    invites: &'a FxHashMap<OwnedRoomId, Invite>,
    parents: &'a FxHashMap<OwnedRoomId, ParentSpace>,
    notices: &'a FxHashSet<OwnedRoomId>,
    others: &'a FxHashMap<OwnedRoomId, Others>,
    rights: &'a FxHashMap<OwnedRoomId, RoomRights>,
    missed: Option<&'a Missed>,
}

fn summary(item: RoomListItem, details: &Details) -> RoomSummary {
    let invite = details.invites.get(item.room_id());
    let inviter = invite
        .filter(|invite| invite.direct)
        .map(|invite| invite.from.clone());
    let invited = item.state() == RoomState::Invited;
    let id: Arc<str> = item.room_id().as_str().into();
    let others = details.others.get(item.room_id());
    let name = others
        .map(|others| others.name.clone())
        .or_else(|| item.cached_display_name())
        .map(display_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| UNNAMED_ROOM.into());
    let unread = Unread::of(&item, details.missed);
    RoomSummary {
        id,
        name,
        is_direct: item.direct_targets_length() > 0 || inviter.is_some(),
        is_space: item.is_space(),
        is_voice: calls::is_voice(item.room_type().as_ref()),
        encrypted: item.encryption_state().is_encrypted(),
        newcomers_read_history: matches!(
            item.history_visibility_or_default(),
            HistoryVisibility::Shared | HistoryVisibility::WorldReadable
        ),
        unread_messages: unread.messages,
        unread_mentions: unread.mentions,
        unread_is_estimate: unread.estimate,
        invited,
        invited_by: invite.filter(|_| invited).map(|invite| invite.from.clone()),
        knocked: item.state() == RoomState::Knocked,
        marked_unread: item.is_marked_unread(),
        place: if item.is_favourite() {
            RoomPlace::Favourite
        } else if item.is_low_priority() {
            RoomPlace::LowPriority
        } else {
            RoomPlace::Normal
        },
        replaced_by: item
            .successor_room()
            .map(|successor| successor.room_id.as_str().into()),
        replaces: item
            .predecessor_room()
            .map(|predecessor| predecessor.room_id.as_str().into()),
        server_notices: details.notices.contains(item.room_id()),
        avatar: room_avatar(&item, others),
        call_members: details
            .calls
            .get(item.room_id())
            .cloned()
            .unwrap_or_default(),
        direct_user: direct_user(&item).or(inviter),
        topic: one_line(&item.topic().unwrap_or_default()).into(),
        address: item.canonical_alias().map(|alias| alias.as_str().into()),
        joined_members: item.joined_members_count(),
        parent_space: details.parents.get(item.room_id()).cloned(),
        rights: details.rights.get(item.room_id()).copied(),
    }
}

fn display_name(name: RoomDisplayName) -> Arc<str> {
    match name {
        RoomDisplayName::Empty => EMPTY_ROOM.into(),
        RoomDisplayName::EmptyWas(previous) => format!("{} (left)", one_line(&previous)).into(),
        other => one_line(&other.to_string()).into(),
    }
}

fn direct_user(item: &RoomListItem) -> Option<Arc<str>> {
    let targets = item.direct_targets();
    let mut users = targets.iter().filter_map(|target| target.as_user_id());
    match (users.next(), users.next()) {
        (Some(user), None) => Some(user.as_str().into()),
        _ => None,
    }
}

fn room_avatar(item: &RoomListItem, others: Option<&Others>) -> Option<MediaRef> {
    if item.state() == RoomState::Invited && !media_previews::shows_invite_pictures() {
        return None;
    }
    let uri = item.avatar_url().or_else(|| {
        if item.direct_targets_length() == 0 {
            return None;
        }
        let hero = item.clone_info().heroes().first().cloned();
        hero.and_then(|hero| hero.avatar_url)
            .or_else(|| others?.avatar.clone())
    });
    avatar::media_ref(uri.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accepted_invite_counts_until_the_room_is_marked_as_direct() {
        assert!(invite_counts(RoomState::Invited, 0));
        assert!(invite_counts(RoomState::Joined, 0));
        assert!(!invite_counts(RoomState::Joined, 1));
        assert!(!invite_counts(RoomState::Left, 0));
    }
}
