use std::{
    path::Path,
    sync::{Arc, LazyLock, Mutex, MutexGuard},
};

use matrix_sdk::{
    Room,
    ruma::{OwnedTransactionId, TransactionId, events::AnyMessageLikeEventContent, serde::Raw},
    send_queue::LocalEchoContent,
};
use matrix_sdk_ui::timeline::EventTimelineItem;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{PickedFile, UploadSource, media};

const FIELD: &str = "dev.kova.album";
const MAX_PICTURES: usize = 100;
const MAX_ID_BYTES: usize = 64;

// The timeline only gives the content of an event that came from the homeserver.
static SENDING: LazyLock<Mutex<FxHashMap<OwnedTransactionId, AlbumMark>>> =
    LazyLock::new(Mutex::default);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AlbumMark {
    id: Arc<str>,
    index: usize,
    count: usize,
}

#[derive(Deserialize)]
struct Marked {
    #[serde(rename = "dev.kova.album")]
    mark: AlbumMark,
}

impl AlbumMark {
    pub fn is_before(&self, next: &Self) -> bool {
        self.id == next.id && self.count == next.count && self.index < next.index
    }

    pub fn of(event: &EventTimelineItem) -> Option<Self> {
        if let Some(json) = event.original_json() {
            return json.get_field::<Marked>("content").ok()??.checked();
        }
        sending().get(event.transaction_id()?).cloned()
    }

    pub fn attach(self, transaction_id: OwnedTransactionId) -> Option<Map<String, Value>> {
        let value = serde_json::to_value(&self).ok()?;
        sending().insert(transaction_id, self);
        Some(Map::from_iter([(FIELD.to_owned(), value)]))
    }
}

impl Marked {
    fn checked(self) -> Option<AlbumMark> {
        let AlbumMark { id, index, count } = &self.mark;
        let fits = (1..=MAX_ID_BYTES).contains(&id.len())
            && (2..=MAX_PICTURES).contains(count)
            && index < count;
        fits.then_some(self.mark)
    }
}

pub(crate) fn marks(files: &[PickedFile]) -> Vec<Option<AlbumMark>> {
    let mut marks = vec![None; files.len()];
    let fitting: Vec<usize> = (0..files.len())
        .filter(|index| fits(&files[*index]))
        .collect();
    for album in fitting.chunks(MAX_PICTURES).filter(|album| album.len() > 1) {
        let id: Arc<str> = TransactionId::new().as_str().into();
        for (index, file) in album.iter().enumerate() {
            marks[*file] = Some(AlbumMark {
                id: id.clone(),
                index,
                count: album.len(),
            });
        }
    }
    marks
}

// Cropping ruins a GIF.
fn fits(file: &PickedFile) -> bool {
    let mime_type = media::mime_type(match &file.source {
        UploadSource::Path(path) => path,
        UploadSource::Data { name, .. } => Path::new(name),
    });
    match mime_type.type_() {
        mime::IMAGE => mime_type.subtype() != mime::GIF,
        kind => kind == mime::VIDEO,
    }
}

pub(crate) async fn recall(room: &Room) {
    let Ok((waiting, _)) = room.send_queue().subscribe().await else {
        return;
    };
    let marked = waiting.into_iter().filter_map(|echo| {
        let LocalEchoContent::Event {
            serialized_event, ..
        } = echo.content
        else {
            return None;
        };
        Some((echo.transaction_id, read(serialized_event.raw().0)?))
    });
    sending().extend(marked);
}

fn read(content: &Raw<AnyMessageLikeEventContent>) -> Option<AlbumMark> {
    content.deserialize_as_unchecked::<Marked>().ok()?.checked()
}

fn sending() -> MutexGuard<'static, FxHashMap<OwnedTransactionId, AlbumMark>> {
    SENDING.lock().expect("album marks lock is not poisoned")
}

#[cfg(test)]
pub(super) fn mark(id: &str, index: usize, count: usize) -> AlbumMark {
    AlbumMark {
        id: id.into(),
        index,
        count,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn places(names: &[&str]) -> Vec<Option<(usize, usize)>> {
        let files: Vec<PickedFile> = names
            .iter()
            .map(|name| PickedFile {
                source: UploadSource::Path(name.into()),
                details: None,
            })
            .collect();
        let found = marks(&files);
        let mut ids = found.iter().flatten().map(|mark| &mark.id);
        let first = ids.next();
        assert!(ids.all(|id| Some(id) == first));
        let place = |mark: &AlbumMark| (mark.index, mark.count);
        found.iter().map(|mark| mark.as_ref().map(place)).collect()
    }

    #[test]
    fn only_several_still_pictures_of_one_send_get_a_mark() {
        assert_eq!(
            places(&["a.jpg", "b.GIF", "c.mp4", "d.pdf", "e.png"]),
            [Some((0, 3)), None, Some((1, 3)), None, Some((2, 3))]
        );
        assert_eq!(places(&["a.jpg"]), [None]);
        assert_eq!(places(&["a.gif", "b.jpg", "c.gif"]), [None, None, None]);
    }

    #[test]
    fn marks_outside_the_limits_are_ignored() {
        let long = "x".repeat(MAX_ID_BYTES + 1);
        for (value, valid) in [
            (json!({ "id": "a", "index": 1, "count": 2 }), true),
            (json!({ "id": "", "index": 1, "count": 2 }), false),
            (json!({ "id": long, "index": 1, "count": 2 }), false),
            (json!({ "id": "a", "index": 2, "count": 2 }), false),
            (json!({ "id": "a", "index": 0, "count": 1 }), false),
            (json!({ "id": "a", "index": 0, "count": 101 }), false),
            (json!({ "id": "a", "index": -1, "count": 2 }), false),
            (json!("a"), false),
        ] {
            let content = Raw::new(&json!({ FIELD: value })).unwrap().cast_unchecked();
            assert_eq!(read(&content).is_some(), valid, "{value}");
        }
    }
}
