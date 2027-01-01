use std::time::Duration;

use matrix_sdk::Room;
use tokio::sync::broadcast::error::RecvError;

use crate::{
    Error,
    calls::{
        Arrival,
        members::announced,
        membership::{Announced, livekit_identity, member_id},
        servers::{Access, CallServers},
        transport::Transport,
    },
};

const ACTION: &str = "join the call";
const CALLER_PATIENCE: Duration = Duration::from_secs(10);
pub(super) const OVER: &str = "The call is already over.";

pub(super) async fn find_server(
    room: &Room,
    arrival: Arrival,
    direct: bool,
) -> Result<(CallServers, Access), Error> {
    if arrival == Arrival::Answering {
        let waited = kova_platform::time::timeout(CALLER_PATIENCE, caller(room)).await;
        waited.map_err(|_| Error::Refused {
            action: ACTION,
            reason: OVER,
        })?;
    }
    let servers = CallServers::find(room).await?;
    let mut members: Vec<Announced> = others(room).await;
    members.sort_by_key(|member| member.membership.since);
    let transports: Vec<Transport> = members
        .into_iter()
        .filter_map(|member| member.transport)
        .collect();
    let access = servers.choose(&transports, direct).await?;
    Ok((servers, access))
}

// Accepting a call joins the one that rings, it never starts another one.
async fn caller(room: &Room) {
    let mut info = room.subscribe_info();
    let mut sticky = room.sticky_events().subscribe();
    let is_there = |member: &Announced| member.membership.user_id != room.own_user_id().as_str();
    while !others(room).await.iter().any(is_there) {
        tokio::select! {
            Some(_) = info.next() => {}
            Ok(_) | Err(RecvError::Lagged(_)) = sticky.recv() => {}
            else => return,
        }
    }
}

async fn others(room: &Room) -> Vec<Announced> {
    let own = own_identity(room);
    let mut members = announced(room).await;
    members.retain(|member| member.membership.identity() != own);
    members
}

pub(super) fn own_identity(room: &Room) -> String {
    let client = room.client();
    let user_id = room.own_user_id().as_str();
    let device_id = client.device_id().expect("session is logged in");
    livekit_identity(user_id, &member_id(user_id, device_id.as_str()))
}
