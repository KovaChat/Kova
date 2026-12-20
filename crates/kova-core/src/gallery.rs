use std::sync::Arc;

use matrix_sdk::ruma::events::{
    AnySyncMessageLikeEvent, AnySyncTimelineEvent, SyncMessageLikeEvent,
    room::message::{FormattedBody, MessageType, Relation},
};
use serde_json::{Map, Value};

use crate::{Audio, File, Image, MessageBody, RichText, Video, timeline_item};

const TYPES: [&str; 2] = ["m.gallery", "dm.filament.gallery"];
const ITEMS: &str = "itemtypes";
const ITEM_TYPE: &str = "itemtype";
const MESSAGE_TYPE: &str = "msgtype";
const MOST_ITEMS: usize = 64;

#[derive(Clone, Debug)]
pub struct Gallery {
    pub items: Vec<GalleryItem>,
    pub caption: Option<Arc<RichText>>,
}

#[derive(Clone, Debug)]
pub enum GalleryItem {
    Image(Image),
    Video(Video),
    Audio(Audio),
    File(File),
}

pub(crate) fn is_gallery(message_type: &MessageType) -> bool {
    TYPES.contains(&message_type.msgtype())
}

pub(crate) fn is_new(event: &AnySyncTimelineEvent) -> bool {
    let AnySyncTimelineEvent::MessageLike(AnySyncMessageLikeEvent::RoomMessage(
        SyncMessageLikeEvent::Original(message),
    )) = event
    else {
        return false;
    };
    let replaces = matches!(message.content.relates_to, Some(Relation::Replacement(_)));
    !replaces && is_gallery(&message.content.msgtype)
}

pub(crate) fn body(message_type: &MessageType, plain: &str) -> Option<MessageBody> {
    if !is_gallery(message_type) {
        return None;
    }
    let data = message_type.data();
    let items: Vec<GalleryItem> = data
        .get(ITEMS)?
        .as_array()?
        .iter()
        .take(MOST_ITEMS)
        .filter_map(item)
        .collect();
    if items.is_empty() {
        return None;
    }
    let formatted = formatted(&data);
    let caption = Some(plain).filter(|plain| !plain.trim().is_empty());
    Some(MessageBody::Gallery(Gallery {
        items,
        caption: timeline_item::caption(caption, formatted.as_ref()),
    }))
}

fn formatted(data: &Map<String, Value>) -> Option<FormattedBody> {
    serde_json::from_value(Value::Object(data.clone())).ok()
}

fn item(value: &Value) -> Option<GalleryItem> {
    let mut content = value.as_object()?.clone();
    let kind = content.remove(ITEM_TYPE)?;
    content.insert(MESSAGE_TYPE.to_owned(), kind);
    let message_type: MessageType = serde_json::from_value(Value::Object(content)).ok()?;
    match timeline_item::body(&message_type, message_type.body()) {
        MessageBody::Image(image) => Some(GalleryItem::Image(image)),
        MessageBody::Video(video) => Some(GalleryItem::Video(video)),
        MessageBody::Audio(audio) => Some(GalleryItem::Audio(audio)),
        MessageBody::File(file) => Some(GalleryItem::File(file)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn gallery(items: Value) -> Option<Gallery> {
        let message = json!({
            "msgtype": "dm.filament.gallery",
            "body": "From the trip",
            "itemtypes": items,
        });
        let message: MessageType = serde_json::from_value(message).unwrap();
        match body(&message, message.body())? {
            MessageBody::Gallery(gallery) => Some(gallery),
            _ => None,
        }
    }

    #[test]
    fn broken_items_are_skipped_and_the_number_is_limited() {
        let image = json!({ "itemtype": "m.image", "body": "a.jpg", "url": "mxc://x.org/a" });
        let found = gallery(json!([
            image,
            { "itemtype": "m.image", "body": "no file" },
            { "itemtype": "m.text", "body": "text" },
            { "body": "nothing" },
            7,
            { "itemtype": "m.file", "body": "b.pdf", "url": "mxc://x.org/b" },
        ]))
        .unwrap();
        assert!(matches!(
            found.items[..],
            [GalleryItem::Image(_), GalleryItem::File(_)]
        ));
        assert!(found.caption.is_some());
        let many = gallery(Value::Array(vec![image; 500])).unwrap();
        assert_eq!(many.items.len(), MOST_ITEMS);
        assert!(gallery(json!([])).is_none() && gallery(json!("x")).is_none());
    }
}
