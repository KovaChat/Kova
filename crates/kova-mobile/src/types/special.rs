use std::sync::Arc;

use crate::cross::{FromCore, IntoCore};

use super::*;

#[derive(uniffi::Record)]
pub struct MediaRef {
    pub key: String,
    pub encryption: Option<String>,
    pub hidden: bool,
    #[uniffi(default = false)]
    pub web: bool,
}

impl FromCore<kova_core::MediaRef> for MediaRef {
    fn from_core(media: kova_core::MediaRef) -> Self {
        Self {
            encryption: media.encryption(),
            hidden: media.hidden,
            web: media.web,
            key: media.key.as_ref().into(),
        }
    }
}

impl IntoCore<kova_core::MediaRef> for MediaRef {
    fn into_core(self) -> kova_core::MediaRef {
        kova_core::MediaRef::from_parts(
            &self.key,
            self.encryption.as_deref(),
            self.hidden,
            self.web,
        )
    }
}

#[derive(uniffi::Record)]
pub struct MessageId {
    pub value: String,
    pub sent: bool,
}

impl FromCore<kova_core::MessageId> for MessageId {
    fn from_core(id: kova_core::MessageId) -> Self {
        Self {
            value: id.value().into(),
            sent: id.event_id().is_some(),
        }
    }
}

impl IntoCore<kova_core::MessageId> for MessageId {
    fn into_core(self) -> kova_core::MessageId {
        kova_core::MessageId::from_value(&self.value, self.sent)
    }
}

#[derive(uniffi::Record)]
pub struct Problem {
    pub message: String,
    pub reason: Option<String>,
    pub cancelled: bool,
    pub offline: bool,
}

impl FromCore<kova_core::Error> for Problem {
    fn from_core(error: kova_core::Error) -> Self {
        Self {
            message: error.sentence(),
            reason: error.reason().map(str::to_owned),
            cancelled: error.is_cancelled(),
            offline: error.waits_for_connection(),
        }
    }
}

impl FromCore<kova_core::GifError> for Problem {
    fn from_core(error: kova_core::GifError) -> Self {
        Self {
            message: error.to_string(),
            reason: None,
            cancelled: false,
            offline: false,
        }
    }
}

#[derive(uniffi::Object)]
pub struct VideoFeed(pub(crate) kova_core::VideoFeed);

#[uniffi::export]
impl VideoFeed {
    pub fn id(&self) -> String {
        self.0.id.as_ref().into()
    }

    pub fn device(&self) -> String {
        self.0.device.as_ref().into()
    }

    pub fn user_id(&self) -> String {
        self.0.user_id.as_ref().into()
    }

    pub fn name(&self) -> String {
        self.0.name.as_ref().into()
    }

    pub fn is_screen(&self) -> bool {
        self.0.screen
    }

    pub fn is_own(&self) -> bool {
        self.0.own
    }

    pub fn set_display_size(&self, width: u32, height: u32) {
        self.0.set_display_size(width, height);
    }
}

impl FromCore<kova_core::VideoFeed> for Arc<VideoFeed> {
    fn from_core(feed: kova_core::VideoFeed) -> Self {
        Self::new(VideoFeed(feed))
    }
}

#[derive(uniffi::Record)]
pub struct TagCounts {
    pub tagged: Vec<u32>,
    pub untagged: u32,
}

#[derive(uniffi::Object)]
pub struct GifLibrary(Arc<kova_core::GifLibrary>);

#[uniffi::export]
impl GifLibrary {
    pub fn favorites(&self) -> Vec<Favorite> {
        FromCore::from_core(self.0.favorites().to_vec())
    }

    pub fn favorite(&self, url: String) -> Option<Favorite> {
        FromCore::from_core(self.0.favorite(&url).cloned())
    }

    pub fn tags(&self) -> Vec<String> {
        FromCore::from_core(self.0.tags.clone())
    }

    pub fn recent(&self) -> Vec<Gif> {
        FromCore::from_core(self.0.recent.clone())
    }

    pub fn is_hidden(&self, tag: u16) -> bool {
        self.0.is_hidden(tag)
    }

    pub fn tag_counts(&self) -> TagCounts {
        let (tagged, untagged) = self.0.tag_counts();
        TagCounts { tagged, untagged }
    }

    pub fn tile_size(&self) -> u16 {
        self.0.tile_size
    }

    pub fn filter(
        &self,
        collection: Collection,
        query: String,
        tag: Option<u16>,
        untagged: bool,
    ) -> Vec<Gif> {
        FromCore::from_core(self.0.filter(collection.into_core(), &query, tag, untagged))
    }
}

impl FromCore<Arc<kova_core::GifLibrary>> for Arc<GifLibrary> {
    fn from_core(library: Arc<kova_core::GifLibrary>) -> Self {
        Self::new(GifLibrary(library))
    }
}

#[derive(uniffi::Record)]
pub struct RichText {
    pub blocks: Vec<Block>,
    pub jumbo: bool,
}

impl FromCore<kova_core::RichText> for RichText {
    fn from_core(text: kova_core::RichText) -> Self {
        Self {
            jumbo: kova_core::is_jumbo(&text),
            blocks: FromCore::from_core(text.blocks),
        }
    }
}
