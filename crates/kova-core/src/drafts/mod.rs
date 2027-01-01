mod entries;
mod sync;

use std::sync::Arc;

use matrix_sdk::{
    Client, ComposerDraft, ComposerDraftType, Room,
    ruma::{EventId, OwnedEventId, RoomId},
};
use matrix_sdk_ui::timeline::TimelineEventItemId;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, MessageId};

pub(crate) use sync::Drafts;

const SAVE_ACTION: &str = "save the draft";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    pub target: DraftTarget,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DraftTarget {
    #[default]
    New,
    Reply(MessageId),
    Edit(MessageId),
}

pub(crate) fn load(
    room: Room,
    room_id: Arc<str>,
    thread_id: Option<Arc<str>>,
    events: &UnboundedSender<Event>,
) {
    let events = events.clone();
    kova_platform::task::spawn(async move {
        let root = thread_id.as_deref().and_then(|id| EventId::parse(id).ok());
        if let Ok(Some(saved)) = room.load_composer_draft(root.as_deref()).await
            && !saved.plain_text.is_empty()
        {
            let _ = events.send(Event::Draft {
                room_id,
                thread_id,
                draft: Draft {
                    text: saved.plain_text,
                    target: from_sdk(saved.draft_type),
                },
            });
        }
    });
}

async fn save(
    client: &Client,
    room_id: &str,
    thread_id: Option<&str>,
    draft: Draft,
    events: &UnboundedSender<Event>,
) {
    let Some(room) = RoomId::parse(room_id)
        .ok()
        .and_then(|parsed| client.get_room(&parsed))
    else {
        return;
    };
    let root = thread_id.and_then(|id| EventId::parse(id).ok());
    let saved = if draft.text.trim().is_empty() {
        room.clear_composer_draft(root.as_deref()).await
    } else {
        room.save_composer_draft(
            ComposerDraft {
                plain_text: draft.text,
                html_text: None,
                draft_type: to_sdk(draft.target),
                attachments: Vec::new(),
            },
            root.as_deref(),
        )
        .await
    };
    if let Err(error) = saved {
        let _ = events.send(Event::Failed(Error::matrix(SAVE_ACTION)(&error)));
    }
}

fn message_id(event_id: &str) -> Option<MessageId> {
    let event_id = EventId::parse(event_id).ok()?;
    Some(MessageId(TimelineEventItemId::EventId(event_id)))
}

fn from_sdk(kind: ComposerDraftType) -> DraftTarget {
    let id = |event_id| MessageId(TimelineEventItemId::EventId(event_id));
    match kind {
        ComposerDraftType::NewMessage => DraftTarget::New,
        ComposerDraftType::Reply { event_id } => DraftTarget::Reply(id(event_id)),
        ComposerDraftType::Edit { event_id } => DraftTarget::Edit(id(event_id)),
    }
}

fn to_sdk(target: DraftTarget) -> ComposerDraftType {
    let sent = |id: MessageId| -> Option<OwnedEventId> {
        match id.0 {
            TimelineEventItemId::EventId(event_id) => Some(event_id),
            TimelineEventItemId::TransactionId(_) => None,
        }
    };
    match target {
        DraftTarget::New => ComposerDraftType::NewMessage,
        DraftTarget::Reply(id) => sent(id).map_or(ComposerDraftType::NewMessage, |event_id| {
            ComposerDraftType::Reply { event_id }
        }),
        DraftTarget::Edit(id) => sent(id).map_or(ComposerDraftType::NewMessage, |event_id| {
            ComposerDraftType::Edit { event_id }
        }),
    }
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::event_id;

    use super::*;

    #[test]
    fn reply_and_edit_drafts_keep_their_message() {
        let id = MessageId(TimelineEventItemId::EventId(event_id!("$a").to_owned()));
        for target in [
            DraftTarget::New,
            DraftTarget::Reply(id.clone()),
            DraftTarget::Edit(id),
        ] {
            assert_eq!(from_sdk(to_sdk(target.clone())), target);
        }
    }
}
