use matrix_sdk::{Client, ruma::OwnedRoomId};
use serde_json::{Value, json};

use crate::{
    Error, account_data,
    emoji::{
        PackRef,
        packs::{ROOM_TYPES, USER_TYPES},
    },
    room_state,
};

pub(super) fn parse_room(room_id: &str, action: &'static str) -> Result<OwnedRoomId, Error> {
    OwnedRoomId::try_from(room_id).map_err(|error| Error::matrix(action)(&error))
}

pub(super) async fn read(client: &Client, pack: &PackRef) -> Result<Value, Error> {
    let action = "read the emoji pack";
    match pack {
        PackRef::Personal => account_data::fetch(client, USER_TYPES[0], action).await,
        PackRef::Room { room_id, state_key } => {
            let room_id = parse_room(room_id, action)?;
            for kind in ROOM_TYPES {
                if let Some(content) =
                    room_state::event_content_at(client, &room_id, kind.into(), state_key)
                        .await
                        .map_err(|error| Error::matrix(action)(&error))?
                {
                    return Ok(content);
                }
            }
            Ok(json!({}))
        }
    }
}

pub(super) async fn write(client: &Client, pack: &PackRef, content: &Value) -> Result<(), Error> {
    let action = "save the emoji pack";
    match pack {
        PackRef::Personal => account_data::write(client, USER_TYPES[0], content, action).await,
        PackRef::Room { room_id, state_key } => {
            let parsed = parse_room(room_id, action)?;
            let room = client
                .get_room(&parsed)
                .ok_or_else(|| Error::text(action, format!("{room_id} is not a known room")))?;
            room.send_state_event_raw(ROOM_TYPES[0], state_key, content.clone())
                .await
                .map_err(|error| Error::matrix(action)(&error))?;
            let _ = room
                .send_state_event_raw(ROOM_TYPES[1], state_key, content.clone())
                .await;
            Ok(())
        }
    }
}
