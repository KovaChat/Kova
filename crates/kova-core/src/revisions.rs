use std::{ops::Range, sync::Arc};

use matrix_sdk::{
    Room, check_validity_of_replacement_events,
    deserialized_responses::TimelineEvent,
    ruma::{
        EventId,
        events::{AnySyncTimelineEvent, relation::RelationType},
        serde::Raw,
    },
};
use matrix_sdk_ui::timeline::TimelineItemContent;
use serde::Deserialize;

use crate::{Error, threads::content_text, word_changes::replaced_words};

const ENCRYPTED_TYPE: &str = "m.room.encrypted";
const ACTION: &str = "load the edits";

#[derive(Clone, Debug)]
pub struct Revision {
    pub timestamp_ms: u64,
    pub text: Arc<str>,
    pub replaced: Vec<Range<usize>>,
}

pub(crate) async fn load(room: &Room, event_id: &EventId) -> Result<Vec<Revision>, Error> {
    let edits = Some(vec![RelationType::Replacement]);
    let (original, mut edits) = room
        .load_or_fetch_event_with_relations(event_id, edits, None)
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))?;
    edits.retain(|edit| replaces(&original, edit));
    edits.sort_by_key(TimelineEvent::timestamp);
    let mut revisions = Vec::with_capacity(edits.len() + 1);
    for event in std::iter::once(original).chain(edits) {
        let timestamp = event.timestamp();
        if let Some(content) = TimelineItemContent::from_event(room, event).await {
            revisions.push(Revision {
                timestamp_ms: timestamp.map_or(0, |timestamp| timestamp.get().into()),
                text: match content.as_message() {
                    Some(message) => message.body().into(),
                    None => content_text(&content),
                },
                replaced: Vec::new(),
            });
        }
    }
    for index in 1..revisions.len() {
        revisions[index - 1].replaced =
            replaced_words(&revisions[index - 1].text, &revisions[index].text);
    }
    Ok(revisions)
}

pub(crate) struct LatestText {
    pub sent: Arc<str>,
    pub latest: Arc<str>,
}

pub(crate) async fn latest(room: &Room, event_id: &EventId) -> Option<LatestText> {
    let (original, edit) = match cached(room, event_id).await {
        Some((original, edits)) => {
            let edit = newest(&original, edits);
            (original, edit)
        }
        None => (room.event(event_id, None).await.ok()?, None),
    };
    let edit = match edit {
        Some(edit) => edit,
        None => bundled(room, &original)
            .await
            .filter(|edit| replaces(&original, edit))?,
    };
    Some(LatestText {
        sent: content_text(&TimelineItemContent::from_event(room, original).await?),
        latest: content_text(&TimelineItemContent::from_event(room, edit).await?),
    })
}

pub(crate) async fn cached_edit(room: &Room, event_id: &EventId) -> Option<TimelineEvent> {
    let (original, edits) = cached(room, event_id).await?;
    newest(&original, edits)
}

fn newest(original: &TimelineEvent, edits: Vec<TimelineEvent>) -> Option<TimelineEvent> {
    edits
        .into_iter()
        .filter(|edit| replaces(original, edit))
        .max_by_key(TimelineEvent::timestamp)
}

async fn cached(room: &Room, event_id: &EventId) -> Option<(TimelineEvent, Vec<TimelineEvent>)> {
    let client = room.client();
    let (cache, _guard) = client.event_cache()?.room(room.room_id()).await.ok()?;
    let edits = Some(vec![RelationType::Replacement]);
    cache
        .find_event_with_relations(event_id, edits)
        .await
        .ok()?
}

async fn bundled(room: &Room, original: &TimelineEvent) -> Option<TimelineEvent> {
    #[derive(Deserialize)]
    struct Unsigned {
        #[serde(rename = "m.relations")]
        relations: Relations,
    }
    #[derive(Deserialize)]
    struct Relations {
        #[serde(rename = "m.replace")]
        replace: Raw<AnySyncTimelineEvent>,
    }
    let unsigned: Unsigned = original.raw().get_field("unsigned").ok()??;
    let edit = unsigned.relations.replace;
    let kind: String = edit.get_field("type").ok()??;
    if kind == ENCRYPTED_TYPE {
        return room
            .decrypt_event(edit.cast_ref_unchecked(), None)
            .await
            .ok();
    }
    Some(TimelineEvent::from_plaintext(edit))
}

pub(crate) fn replaces(original: &TimelineEvent, edit: &TimelineEvent) -> bool {
    check_validity_of_replacement_events(
        original.raw(),
        original.encryption_info().map(|info| &**info),
        edit.raw(),
        edit.encryption_info().map(|info| &**info),
    )
    .is_ok()
}
