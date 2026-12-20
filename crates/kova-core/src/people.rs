use std::sync::Arc;

use futures_util::{StreamExt, stream};
use matrix_sdk::{Client, RoomMemberships};
use rustc_hash::FxHashMap;

use crate::one_line::member_name;
use crate::{MediaRef, avatar};

const MAX_PEOPLE: usize = 5000;
const CONCURRENCY: usize = 4;

#[derive(Clone, Debug)]
pub struct Person {
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
}

pub(crate) async fn load(client: &Client) -> Vec<Person> {
    let own_user = client.user_id();
    let rooms = client
        .joined_rooms()
        .into_iter()
        .filter(|room| !room.is_space());
    let lists: Vec<_> = stream::iter(rooms)
        .map(|room| async move {
            room.members_no_sync(RoomMemberships::JOIN)
                .await
                .unwrap_or_default()
        })
        .buffer_unordered(CONCURRENCY)
        .collect()
        .await;
    let mut people: FxHashMap<Arc<str>, (Arc<str>, Option<MediaRef>)> = FxHashMap::default();
    for member in lists.iter().flatten() {
        if people.len() >= MAX_PEOPLE {
            break;
        }
        if Some(member.user_id()) != own_user {
            people
                .entry(member.user_id().as_str().into())
                .or_insert_with(|| (member_name(member), avatar::media_ref(member.avatar_url())));
        }
    }
    people
        .into_iter()
        .map(|(user_id, (name, avatar))| Person {
            user_id,
            name,
            avatar,
        })
        .collect()
}
