use std::{fmt, sync::Arc};

use matrix_sdk::ruma::{OwnedRoomId, events::room::message::RoomMessageEventContent};
use matrix_sdk_ui::timeline::{
    EventTimelineItem, MsgLikeKind, Timeline, TimelineEventItemId, TimelineItemContent,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::one_line::line;
use crate::{Event, MessageId, timeline_item::profile_name};

const NOTE_FIELD: &str = "dev.kova.forwarded";
const MESSAGE_TYPE: &str = "m.room.message";
const STICKER_TYPE: &str = "m.sticker";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forwarded {
    pub sender_id: Arc<str>,
    pub sender_name: Option<Arc<str>>,
    pub timestamp_ms: u64,
}

#[derive(Debug)]
pub(crate) enum ForwardError {
    NotSent,
    Unsupported,
    UnknownRoom,
    Matrix(matrix_sdk::Error),
}

impl fmt::Display for ForwardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSent => formatter.write_str("the message is not sent yet"),
            Self::Unsupported => formatter.write_str("this kind of message can't be forwarded"),
            Self::UnknownRoom => formatter.write_str("the room is not known"),
            Self::Matrix(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ForwardError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Matrix(error) => Some(error),
            _ => None,
        }
    }
}

pub(crate) fn note(event: &EventTimelineItem) -> Option<Forwarded> {
    let json = event.latest_json()?;
    if !json.json().get().contains(NOTE_FIELD) {
        return None;
    }
    let content: Value = json.get_field("content").ok()??;
    let mut note: Forwarded = serde_json::from_value(content.get(NOTE_FIELD)?.clone()).ok()?;
    note.sender_name = note.sender_name.as_deref().and_then(line);
    Some(note)
}

pub(crate) async fn forward(
    timeline: Arc<Timeline>,
    id: MessageId,
    target: Arc<str>,
    events: UnboundedSender<Event>,
) -> Result<(), ForwardError> {
    let TimelineEventItemId::EventId(event_id) = &id.0 else {
        return Err(ForwardError::NotSent);
    };
    let item = timeline
        .item_by_event_id(event_id)
        .await
        .ok_or(ForwardError::NotSent)?;
    let room = OwnedRoomId::try_from(&*target)
        .ok()
        .and_then(|room_id| timeline.room().client().get_room(&room_id))
        .ok_or(ForwardError::UnknownRoom)?;
    let TimelineItemContent::MsgLike(content) = item.content() else {
        return Err(ForwardError::Unsupported);
    };
    let (event_type, message) = match &content.kind {
        MsgLikeKind::Message(message) => (
            MESSAGE_TYPE,
            serde_json::to_value(RoomMessageEventContent::new(message.msgtype().clone())),
        ),
        MsgLikeKind::Sticker(sticker) => (STICKER_TYPE, serde_json::to_value(sticker.content())),
        _ => return Err(ForwardError::Unsupported),
    };
    let mut message = message.map_err(|_| ForwardError::Unsupported)?;
    message[NOTE_FIELD] = serde_json::to_value(note(&item).unwrap_or_else(|| Forwarded {
        sender_id: item.sender().as_str().into(),
        sender_name: profile_name(item.sender_profile()),
        timestamp_ms: item.timestamp().get().into(),
    }))
    .map_err(|_| ForwardError::Unsupported)?;
    room.send_raw(event_type, message)
        .await
        .map_err(ForwardError::Matrix)?;
    let _ = events.send(Event::Forwarded { room_id: target });
    Ok(())
}
