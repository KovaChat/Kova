use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room, RoomState,
    event_handler::EventHandlerDropGuard,
    ruma::{OwnedRoomId, OwnedUserId, UserId, events::room::member::StrippedRoomMemberEvent},
};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use super::{connected, directory};

pub(super) struct Invites {
    joining: JoinHandle<()>,
    _handler: EventHandlerDropGuard,
}

impl Invites {
    pub fn follow(client: &Client) -> Option<Self> {
        let own = client.user_id()?.to_owned();
        let bots = directory::bots(own.server_name());
        if bots.is_empty() {
            return None;
        }
        let (sender, invited) = mpsc::unbounded_channel();
        for room in client.invited_rooms() {
            let _ = sender.send(room.room_id().to_owned());
        }
        let handler =
            client.add_event_handler(move |event: StrippedRoomMemberEvent, room: Room| {
                if event.state_key == own {
                    let _ = sender.send(room.room_id().to_owned());
                }
                async {}
            });
        let bots = bots.into_iter().map(|(service, bot)| (service.id, bot));
        Some(Self {
            joining: kova_platform::task::spawn(join_all(client.clone(), bots.collect(), invited)),
            _handler: client.event_handler_drop_guard(handler),
        })
    }
}

impl Drop for Invites {
    fn drop(&mut self) {
        self.joining.abort();
    }
}

async fn join_all(
    client: Client,
    bots: Vec<(&'static str, OwnedUserId)>,
    mut invited: UnboundedReceiver<OwnedRoomId>,
) {
    while let Some(room_id) = invited.recv().await {
        let networks = connected::read(&client).await;
        if let Some(room) = client.get_room(&room_id) {
            for (_, bot) in bots.iter().filter(|(id, _)| networks.contains(*id)) {
                join_if_from(&room, bot).await;
            }
        }
    }
}

pub(super) async fn join_waiting(client: &Client, bot: &UserId) {
    for room in client.invited_rooms() {
        join_if_from(&room, bot).await;
    }
}

async fn join_if_from(room: &Room, bot: &UserId) {
    if room.state() == RoomState::Invited
        && let Ok(invite) = room.invite_details().await
        && invite.inviter_id == bot
    {
        let _ = room.join().await;
    }
}
