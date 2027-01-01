use std::sync::{Arc, Mutex};

use matrix_sdk::ruma::{EventId, OwnedEventId};
use matrix_sdk_ui::{
    eyeball_im::VectorDiff,
    timeline::{Timeline, TimelineItem as SdkTimelineItem},
};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
    ListChange, TimelineItem,
    media_previews::Curtain,
    revisions::{self, LatestText},
    timeline_item,
};

type Edited = Arc<Mutex<FxHashMap<Arc<str>, LatestText>>>;

pub(crate) struct Originals {
    timeline: Arc<Timeline>,
    curtain: Curtain,
    requested: FxHashSet<OwnedEventId>,
    edited: Edited,
}

impl Originals {
    pub async fn new(timeline: Arc<Timeline>, curtain: Curtain) -> Self {
        let mut originals = Self {
            timeline,
            curtain,
            requested: FxHashSet::default(),
            edited: Edited::default(),
        };
        for item in originals.timeline.items().await {
            originals.request(&item);
        }
        originals
    }

    pub fn changes(
        &mut self,
        diffs: Vec<VectorDiff<Arc<SdkTimelineItem>>>,
    ) -> Vec<ListChange<TimelineItem>> {
        for diff in &diffs {
            match diff {
                VectorDiff::Append { values } | VectorDiff::Reset { values } => {
                    for item in values {
                        self.request(item);
                    }
                }
                VectorDiff::PushFront { value }
                | VectorDiff::PushBack { value }
                | VectorDiff::Insert { value, .. }
                | VectorDiff::Set { value, .. } => self.request(value),
                _ => {}
            }
        }
        diffs
            .into_iter()
            .map(|diff| ListChange::from_diff(diff, |item| self.convert(&item)))
            .collect()
    }

    pub fn convert(&self, item: &SdkTimelineItem) -> TimelineItem {
        let mut item = self.curtain.item(item);
        if let TimelineItem::Message(message) = &mut item
            && let Some(reply) = &mut message.reply
            && let Some(edited) = lock(&self.edited).get(&reply.event_id)
            && reply.text.as_ref() == Some(&edited.sent)
        {
            reply.text = Some(edited.latest.clone());
        }
        item
    }

    fn request(&mut self, item: &SdkTimelineItem) {
        let Some((reply, original)) = timeline_item::lacks_original(item) else {
            return;
        };
        if self.requested.insert(reply.to_owned()) {
            kova_platform::task::spawn(load(
                self.timeline.clone(),
                self.edited.clone(),
                reply.to_owned(),
                original.to_owned(),
            ));
        }
    }
}

async fn load(
    timeline: Arc<Timeline>,
    edited: Edited,
    reply: OwnedEventId,
    original: OwnedEventId,
) {
    if let Some(text) = latest(&timeline, &original).await {
        lock(&edited).insert(original.as_str().into(), text);
    }
    let _ = timeline.fetch_details_for_event(&reply).await;
}

async fn latest(timeline: &Timeline, original: &EventId) -> Option<LatestText> {
    if timeline.item_by_event_id(original).await.is_some() {
        return None;
    }
    revisions::latest(timeline.room(), original).await
}

fn lock(edited: &Edited) -> std::sync::MutexGuard<'_, FxHashMap<Arc<str>, LatestText>> {
    edited.lock().expect("edited texts lock is not poisoned")
}
