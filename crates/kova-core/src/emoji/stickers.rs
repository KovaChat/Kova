use std::sync::Arc;

use matrix_sdk::ruma::{
    OwnedMxcUri, UInt,
    events::{room::ImageInfo, sticker::StickerEventContent},
};

use crate::MediaRef;

use super::Emoji;

#[derive(Clone, Debug)]
pub struct Sticker {
    pub emoji: Emoji,
    pub body: Arc<str>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub mimetype: Option<Arc<str>>,
}

#[derive(Clone, Debug)]
pub struct StickerPack {
    pub id: Arc<str>,
    pub name: Option<Arc<str>>,
    pub avatar: Option<MediaRef>,
    pub stickers: Vec<Sticker>,
}

pub(crate) fn content(sticker: &Sticker) -> StickerEventContent {
    let mut info = ImageInfo::new();
    info.width = sticker.width.map(UInt::from);
    info.height = sticker.height.map(UInt::from);
    info.mimetype = sticker.mimetype.as_deref().map(str::to_owned);
    StickerEventContent::new(
        sticker.body.to_string(),
        info,
        OwnedMxcUri::from(&*sticker.emoji.key),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticker_events_carry_the_url_body_and_size() {
        let sticker = Sticker {
            emoji: Emoji::from_key("mxc://localhost/cat", Some("cat")),
            body: "A cat".into(),
            width: Some(256),
            height: None,
            mimetype: Some("image/webp".into()),
        };
        let json = serde_json::to_value(content(&sticker)).unwrap();
        assert_eq!(json["url"], "mxc://localhost/cat");
        assert_eq!(json["body"], "A cat");
        assert_eq!(json["info"]["w"], 256);
        assert_eq!(json["info"]["mimetype"], "image/webp");
        assert!(json["info"].get("h").is_none());
    }
}
