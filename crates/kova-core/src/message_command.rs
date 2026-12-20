use std::sync::Arc;

use matrix_sdk_ui::timeline::{SendTarget, Timeline, TimelineEventItemId};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Error, Event, MapPlace, MessageId,
    revisions::{self, Revision},
};

const RETRY_ACTION: &str = "send the message again";
const CANCEL_ACTION: &str = "cancel the message";
const LOCATION_ACTION: &str = "share the location";

#[derive(Debug)]
pub enum MessageCommand {
    Retry(MessageId),
    Cancel(MessageId),
    LoadEdits(MessageId),
    LoadSource(MessageId),
    ShareLocation { place: MapPlace, text: String },
}

impl MessageCommand {
    pub(crate) fn message(&self) -> Option<&MessageId> {
        match self {
            Self::Retry(id) | Self::Cancel(id) | Self::LoadEdits(id) | Self::LoadSource(id) => {
                Some(id)
            }
            Self::ShareLocation { .. } => None,
        }
    }
}

#[derive(Debug)]
pub enum MessageEvent {
    Edits {
        id: MessageId,
        revisions: Vec<Revision>,
    },
    EditsFailed(MessageId),
    Source {
        id: MessageId,
        json: Arc<str>,
    },
}

pub(crate) async fn run(
    timeline: Arc<Timeline>,
    command: MessageCommand,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let failed =
        |action| move |error: matrix_sdk_ui::timeline::Error| Error::matrix(action)(&error);
    match command {
        MessageCommand::Retry(id) => {
            timeline.room().send_queue().set_enabled(true);
            for target in pending(&timeline, &id).await {
                timeline
                    .retry_send(&id.0, target)
                    .await
                    .map_err(failed(RETRY_ACTION))?;
            }
        }
        MessageCommand::Cancel(id) => {
            for target in pending(&timeline, &id).await {
                timeline
                    .abort_send(&id.0, target)
                    .await
                    .map_err(failed(CANCEL_ACTION))?;
            }
        }
        MessageCommand::LoadEdits(id) => {
            let TimelineEventItemId::EventId(event_id) = &id.0 else {
                return Ok(());
            };
            match revisions::load(timeline.room(), event_id).await {
                Ok(revisions) => {
                    let _ = events.send(Event::Message(MessageEvent::Edits { id, revisions }));
                }
                Err(error) => {
                    let _ = events.send(Event::Message(MessageEvent::EditsFailed(id)));
                    return Err(error);
                }
            }
        }
        MessageCommand::LoadSource(id) => {
            let TimelineEventItemId::EventId(event_id) = &id.0 else {
                return Ok(());
            };
            let source = timeline
                .item_by_event_id(event_id)
                .await
                .and_then(|item| pretty(item.latest_json()?.json().get()));
            if let Some(json) = source {
                let _ = events.send(Event::Message(MessageEvent::Source {
                    id,
                    json: json.into(),
                }));
            }
        }
        MessageCommand::ShareLocation { place, text } => {
            let body = if text.trim().is_empty() {
                format!("{}, {}", place.latitude, place.longitude)
            } else {
                text.trim().to_owned()
            };
            timeline
                .send_location(body, place.geo_uri(), None, None, None, None)
                .await
                .map_err(failed(LOCATION_ACTION))?;
        }
    }
    Ok(())
}

async fn pending(timeline: &Timeline, id: &MessageId) -> Vec<SendTarget> {
    let local = matches!(id.0, TimelineEventItemId::TransactionId(_));
    if local {
        return vec![SendTarget::Event];
    }
    let item = match &id.0 {
        TimelineEventItemId::EventId(event_id) => timeline.item_by_event_id(event_id).await,
        TimelineEventItemId::TransactionId(_) => None,
    };
    let mut targets = Vec::new();
    if let Some(item) = item {
        if item.edit_send_state().is_some() {
            targets.push(SendTarget::Edit);
        }
        if item.redaction_send_state().is_some() {
            targets.push(SendTarget::Redaction);
        }
    }
    targets
}

fn pretty(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    serde_json::to_string_pretty(&value).ok()
}
