use std::{sync::Arc, time::Duration};

use matrix_sdk::{
    Client, RoomMemberships,
    ruma::{
        OwnedServerName, ServerName,
        events::{StateEventType, room::policy::RoomPolicyEventContent},
        serde::Base64,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::joined_room;
use crate::{Error, room_state};

const LOAD_ACTION: &str = "load the policy server";
const ACTION: &str = "change the policy server";
const PATH: &str = "/.well-known/matrix/policy_server";
const TIMEOUT: Duration = Duration::from_secs(15);
const LARGEST_ANSWER: usize = 64 * 1024;

#[derive(Deserialize)]
struct Answer {
    public_keys: Keys,
}

#[derive(Deserialize)]
struct Keys {
    ed25519: Base64,
}

pub(super) async fn load(client: &Client, room_id: &str) -> Result<Option<Arc<str>>, Error> {
    let room = joined_room(client, room_id, LOAD_ACTION)?;
    let content: Option<Value> =
        room_state::event_content(client, room.room_id(), StateEventType::RoomPolicy)
            .await
            .map_err(|error| Error::matrix(LOAD_ACTION)(&error))?;
    Ok(content.and_then(|content| Some(content.get("via")?.as_str()?.into())))
}

pub(super) async fn set(
    client: &Client,
    room_id: &str,
    server: Option<&str>,
) -> Result<Option<Arc<str>>, Error> {
    let refused = |reason| Error::Refused {
        action: ACTION,
        reason,
    };
    let room = joined_room(client, room_id, ACTION)?;
    let (content, server) = match server {
        None => (json!({}), None),
        Some(server) => {
            let server: OwnedServerName = ServerName::parse(server.trim())
                .map_err(|_| refused("Enter the name of a homeserver, like example.org."))?;
            let members = room
                .members(RoomMemberships::JOIN)
                .await
                .map_err(|error| Error::matrix(ACTION)(&error))?;
            if !members
                .iter()
                .any(|member| member.user_id().server_name() == server)
            {
                return Err(refused(
                    "Nobody from that server is in this room. Invite its account first.",
                ));
            }
            let key = key(client, &server)
                .await
                .ok_or_else(|| refused("That is not a policy server."))?;
            let name = Arc::from(server.as_str());
            (json!(RoomPolicyEventContent::new(server, key)), Some(name))
        }
    };
    room.send_state_event_raw(&StateEventType::RoomPolicy.to_string(), "", content)
        .await
        .map(|_| server)
        .map_err(|error| Error::matrix(ACTION)(&error))
}

async fn key(client: &Client, server: &ServerName) -> Option<Base64> {
    let http = client.http_client().raw();
    let mut response = http
        .get(format!("https://{server}{PATH}"))
        .timeout(TIMEOUT)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > LARGEST_ANSWER {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let answer: Answer = serde_json::from_slice(&bytes).ok()?;
    Some(answer.public_keys.ed25519)
}
