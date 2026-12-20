use std::sync::Arc;

use matrix_sdk::{
    Client, Room,
    ruma::{
        MilliSecondsSinceUnixEpoch, UInt,
        api::{Direction, client::room::get_event_by_timestamp, error::ErrorKind},
    },
};

use super::joined_room;
use crate::Error;

const ACTION: &str = "jump to the date";
const MOST_STEPS: usize = 20;
const SHOWN_TYPES: [&str; 5] = [
    "m.room.message",
    "m.room.encrypted",
    "m.sticker",
    "m.poll.start",
    "org.matrix.msc3381.poll.start",
];

pub(super) async fn find(
    client: &Client,
    room_id: &str,
    from_ms: u64,
    until_ms: u64,
) -> Result<Option<Arc<str>>, Error> {
    let room = joined_room(client, room_id, ACTION)?;
    let mut sent_ms = from_ms;
    for _ in 0..MOST_STEPS {
        let time = UInt::new(sent_ms).ok_or_else(|| Error::text(ACTION, "no such date"))?;
        let request = get_event_by_timestamp::v1::Request::new(
            room.room_id().to_owned(),
            MilliSecondsSinceUnixEpoch(time),
            Direction::Forward,
        );
        let found = match client.send(request).await {
            Ok(found) => found,
            Err(error) if matches!(error.client_api_error_kind(), Some(ErrorKind::NotFound)) => {
                return Ok(None);
            }
            Err(error) => return Err(Error::matrix(ACTION)(&error)),
        };
        let found_ms = u64::from(found.origin_server_ts.get());
        if found_ms >= until_ms {
            return Ok(None);
        }
        if is_shown(&room, &found.event_id).await {
            return Ok(Some(found.event_id.as_str().into()));
        }
        sent_ms = found_ms.max(sent_ms) + 1;
    }
    Ok(None)
}

async fn is_shown(room: &Room, event_id: &matrix_sdk::ruma::EventId) -> bool {
    let Ok(event) = room.load_or_fetch_event(event_id, None).await else {
        return false;
    };
    let kind = event.raw().get_field::<String>("type").ok().flatten();
    kind.is_some_and(|kind| SHOWN_TYPES.contains(&kind.as_str()))
}
