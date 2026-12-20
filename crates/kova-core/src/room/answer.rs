use matrix_sdk::{
    Client, Room,
    room::reply::{EnforceThread, Reply},
    ruma::{
        EventId,
        events::room::message::{
            AddMentions, MessageType, ReplyWithinThread, RoomMessageEventContent,
            RoomMessageEventContentWithoutRelation,
        },
    },
};

use crate::{Error, emoji, server::joined_room};

const ACTION: &str = "send the answer";

pub(super) async fn send(
    client: &Client,
    room_id: &str,
    thread_id: Option<&str>,
    body: String,
) -> Result<(), Error> {
    let room = joined_room(client, room_id, ACTION)?;
    let content = in_thread(&room, emoji::message(body, None), thread_id)
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))?;
    room.send_queue()
        .send(content.into())
        .await
        .map(drop)
        .map_err(|error| Error::matrix(ACTION)(&error))
}

async fn in_thread(
    room: &Room,
    message: MessageType,
    thread_id: Option<&str>,
) -> Result<RoomMessageEventContent, matrix_sdk::room::reply::ReplyError> {
    let Some(event_id) = thread_id.and_then(|root| EventId::parse(root).ok()) else {
        return Ok(RoomMessageEventContent::new(message));
    };
    let reply = Reply {
        event_id,
        enforce_thread: EnforceThread::Threaded(ReplyWithinThread::No),
        add_mentions: AddMentions::No,
    };
    room.make_reply_event(RoomMessageEventContentWithoutRelation::new(message), reply)
        .await
}
