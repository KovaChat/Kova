use std::sync::LazyLock;

use matrix_sdk::{Client, Room, RoomState};
use tokio::sync::Mutex;

use super::{Notifier, load_avatar};
use crate::{
    Event, media_previews,
    one_line::{member_name, name_or, room_name},
};

const TOLD_KEY: &[u8] = b"kova.invites_told";

static TELLING: LazyLock<Mutex<()>> = LazyLock::new(Mutex::default);

pub(super) async fn post(notifier: Notifier, client: Client, room: Room) {
    if room.state() != RoomState::Invited
        || notifier.status.do_not_disturb()
        || !is_first(&client, &room).await
    {
        return;
    }
    let Ok(invite) = room.invite_details().await else {
        return;
    };
    let direct = room.is_direct().await.unwrap_or(false);
    let inviter = invite.inviter.as_ref();
    let picture = room
        .avatar_url()
        .filter(|_| !direct)
        .or_else(|| inviter.and_then(|member| member.avatar_url().map(ToOwned::to_owned)))
        .filter(|_| media_previews::shows_invite_pictures());
    let quiet = notifier.is_quiet().await;
    let _ = notifier.events.send(Event::Notification {
        direct,
        room_id: room.room_id().as_str().into(),
        sender_id: invite.inviter_id.as_str().into(),
        sender_name: inviter.map_or_else(|| name_or("", invite.inviter_id.as_str()), member_name),
        room_name: room_name(&room),
        body: text(direct, room.is_space()).into(),
        avatar: load_avatar(&client, picture).await,
        thread_id: None,
        quiet,
        invite: true,
    });
}

fn text(direct: bool, space: bool) -> &'static str {
    match (direct, space) {
        (true, _) => "Wants to chat with you",
        (false, true) => "Invited you to this space",
        (false, false) => "Invited you to this room",
    }
}

async fn is_first(client: &Client, room: &Room) -> bool {
    let _one_at_a_time = TELLING.lock().await;
    let store = client.state_store();
    let told = store.get_custom_value(TOLD_KEY).await.ok().flatten();
    let told: Vec<String> = told
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let waiting: Vec<String> = client
        .invited_rooms()
        .iter()
        .map(|room| room.room_id().to_string())
        .collect();
    let Some(now) = remember(told, &waiting, room.room_id().as_str()) else {
        return false;
    };
    match serde_json::to_vec(&now) {
        Ok(bytes) => store.set_custom_value(TOLD_KEY, bytes).await.is_ok(),
        Err(_) => false,
    }
}

fn remember(told: Vec<String>, waiting: &[String], room: &str) -> Option<Vec<String>> {
    if told.iter().any(|known| known == room) {
        return None;
    }
    let mut now = told;
    now.retain(|known| waiting.contains(known));
    now.push(room.to_owned());
    Some(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invite_is_told_once_until_it_is_answered() {
        let list = |ids: &[&str]| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
        let told = remember(Vec::new(), &list(&["!a"]), "!a").unwrap();
        assert_eq!(told, list(&["!a"]));
        assert!(remember(told.clone(), &list(&["!a"]), "!a").is_none());
        let told = remember(told, &list(&["!b"]), "!b").unwrap();
        assert_eq!(told, list(&["!b"]));
        assert!(remember(told, &list(&["!a"]), "!a").is_some());
    }
}
