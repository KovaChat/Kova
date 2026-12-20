use std::sync::Arc;

use matrix_sdk::{
    Client, Room, RoomMemberships,
    room::RoomMember,
    ruma::{OwnedUserId, UserId, events::room::member::MembershipState},
};
use tokio::sync::{Mutex, mpsc::UnboundedSender};

use crate::one_line::{line, member_name};
use crate::{
    Error, Event, MediaRef, avatar,
    members::{self, MAX_LISTED},
};

use super::{ServerEvent, joined_room};

const BATCH: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Membership {
    Joined,
    Invited,
    Banned,
    Knocking,
}

#[derive(Clone, Debug)]
pub struct ServerMember {
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub power_level: i64,
    pub membership: Membership,
    pub reason: Option<Arc<str>>,
    pub changed_by: Option<Arc<str>>,
}

pub(crate) async fn stream(
    client: &Client,
    room_id: Arc<str>,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let action = "load the members";
    let room = joined_room(client, &room_id, action)?;
    let all = room.joined_members_count() <= MAX_LISTED;
    let mut list: Vec<ServerMember> = room
        .members(RoomMemberships::JOIN | RoomMemberships::INVITE | RoomMemberships::BAN)
        .await
        .map_err(|error| Error::matrix(action)(&error))?
        .iter()
        .filter_map(server_member)
        .collect();
    let joined = list
        .iter()
        .filter(|member| member.membership == Membership::Joined)
        .count();
    list.retain(|member| all || !is_plain(member));
    sort(&mut list);
    let total = list.len();
    let mut sent = 0;
    loop {
        let batch: Vec<ServerMember> = list.drain(..list.len().min(BATCH)).collect();
        sent += batch.len();
        let done = sent == total;
        let event = ServerEvent::Members {
            room_id: room_id.clone(),
            members: batch,
            joined,
            first: sent <= BATCH,
            done,
        };
        if events.send(Event::Server(event)).is_err() || done {
            return Ok(());
        }
    }
}

fn server_member(member: &RoomMember) -> Option<ServerMember> {
    let membership = match member.membership() {
        MembershipState::Join => Membership::Joined,
        MembershipState::Invite => Membership::Invited,
        MembershipState::Ban => Membership::Banned,
        _ => return None,
    };
    Some(ServerMember {
        user_id: member.user_id().as_str().into(),
        name: member_name(member),
        avatar: avatar::media_ref(member.avatar_url()),
        power_level: members::level(member.power_level()),
        membership,
        reason: member.event().reason().and_then(line),
        changed_by: None,
    })
}

fn is_plain(member: &ServerMember) -> bool {
    member.membership == Membership::Joined && member.power_level <= 0
}

pub(super) async fn check(
    client: &Client,
    room_id: Arc<str>,
    users: Vec<Arc<str>>,
) -> Result<ServerEvent, Error> {
    let action = "load the members";
    let room = joined_room(client, &room_id, action)?;
    room.sync_members()
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    let mut members = Vec::new();
    for user in &users {
        if let Ok(user) = UserId::parse(&**user)
            && let Ok(Some(member)) = room.get_member_no_sync(&user).await
        {
            members.extend(server_member(&member));
        }
    }
    Ok(ServerEvent::Checked { room_id, members })
}

pub(super) struct Query {
    pub id: u64,
    pub room_id: Arc<str>,
    pub search: String,
    pub also: Vec<Arc<str>>,
    pub offset: usize,
    pub limit: usize,
}

struct Found {
    room_id: Arc<str>,
    search: String,
    users: Vec<OwnedUserId>,
}

#[derive(Clone, Default)]
pub(crate) struct MemberPages(Arc<Mutex<Option<Found>>>);

impl MemberPages {
    pub(super) async fn load(&self, client: &Client, query: Query) -> Result<ServerEvent, Error> {
        let action = "load the members";
        let room = joined_room(client, &query.room_id, action)?;
        let search = query.search.trim().to_lowercase();
        let mut found = self.0.lock().await;
        let known = found.as_ref().is_some_and(|found| {
            query.offset > 0 && found.room_id == query.room_id && found.search == search
        });
        if !known {
            let users = find(&room, &search, &query.also)
                .await
                .map_err(|error| Error::matrix(action)(&error))?;
            *found = Some(Found {
                room_id: query.room_id.clone(),
                search,
                users,
            });
        }
        let users = found.as_ref().map_or(&[][..], |found| &found.users);
        let mut page = Vec::new();
        for user in users.iter().skip(query.offset).take(query.limit) {
            if let Ok(Some(member)) = room.get_member_no_sync(user).await {
                page.extend(server_member(&member));
            }
        }
        Ok(ServerEvent::MemberPage {
            id: query.id,
            room_id: query.room_id,
            total: users.len(),
            members: page,
        })
    }
}

async fn find(
    room: &Room,
    search: &str,
    also: &[Arc<str>],
) -> Result<Vec<OwnedUserId>, matrix_sdk::Error> {
    let mut members = room.members(RoomMemberships::JOIN).await?;
    members.retain(|member| {
        members::level(member.power_level()) <= 0
            && (member.name().to_lowercase().contains(search)
                || member.user_id().as_str().to_lowercase().contains(search)
                || also.iter().any(|user| **user == *member.user_id().as_str()))
    });
    members
        .sort_by_cached_key(|member| (member.name().to_lowercase(), member.user_id().to_owned()));
    Ok(members
        .iter()
        .map(|member| member.user_id().to_owned())
        .collect())
}

fn sort(list: &mut [ServerMember]) {
    list.sort_by_cached_key(|member| {
        (
            std::cmp::Reverse(member.power_level),
            member.name.to_lowercase(),
            member.user_id.clone(),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(name: &str, power_level: i64) -> ServerMember {
        ServerMember {
            user_id: format!("@{name}:localhost").into(),
            name: name.into(),
            avatar: None,
            power_level,
            membership: Membership::Joined,
            reason: None,
            changed_by: None,
        }
    }

    #[test]
    fn members_sort_by_power_then_name_ignoring_case() {
        let mut list = [
            member("zed", 0),
            member("Amy", 0),
            member("root", 100),
            member("mod", 50),
        ];
        sort(&mut list);
        let names: Vec<&str> = list.iter().map(|member| &*member.name).collect();
        assert_eq!(names, vec!["root", "mod", "Amy", "zed"]);
    }
}
