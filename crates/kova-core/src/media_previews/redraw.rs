use std::{future, sync::Arc};

use matrix_sdk_ui::{eyeball_im::Vector, timeline::TimelineItem as SdkTimelineItem};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use super::{Change, MediaVisibility};
use crate::{ListChange, TimelineItem};

pub(crate) async fn next_change(changes: &mut Option<Receiver<Change>>) -> Change {
    while let Some(receiver) = changes {
        match receiver.recv().await {
            Ok(Change::Invites) => {}
            Ok(change) => return change,
            Err(RecvError::Lagged(_)) => return Change::Everything,
            Err(RecvError::Closed) => *changes = None,
        }
    }
    future::pending().await
}

pub(crate) fn redrawn(
    change: &Change,
    items: &Vector<Arc<SdkTimelineItem>>,
    convert: impl Fn(&SdkTimelineItem) -> TimelineItem,
) -> Vec<ListChange<TimelineItem>> {
    let concerns = |item: &SdkTimelineItem| match change {
        Change::Message(event_id) => item
            .as_event()
            .and_then(|event| event.event_id())
            .is_some_and(|id| id.as_str() == &**event_id),
        _ => true,
    };
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| concerns(item))
        .filter_map(|(index, item)| {
            let value = convert(item);
            has_pictures(&value).then_some(ListChange::Set { index, value })
        })
        .collect()
}

fn has_pictures(item: &TimelineItem) -> bool {
    let TimelineItem::Message(message) = item else {
        return false;
    };
    message.media != MediaVisibility::None
        || !message.links.is_empty()
        || message.reactions.iter().any(|found| found.media.is_some())
        || message.has_emoticons()
}
