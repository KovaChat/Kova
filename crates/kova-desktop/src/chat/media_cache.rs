use std::{collections::hash_map::Entry, ops::Range, sync::Arc};

use gpui::{App, Context, Image, ImageFormat, ImageSource, RenderImage, prelude::*};
use image::{Frame, imageops::FilterType};
use kova_core::MediaRef;
use rustc_hash::FxHashMap;

use super::media::BLUR_SIZE;
use super::{
    ChatView,
    slides::SlideMedia,
    timeline::{Content, Row},
};

const HEIC_THUMBNAIL_SIZE: (u32, u32) = (800, 600);
const HEIC_FULL_SIZE: (u32, u32) = (4096, 4096);

pub enum MediaState {
    Loading,
    Ready(ImageSource),
    Failed,
}

#[derive(Default)]
pub struct MediaCache {
    pub(super) entries: FxHashMap<(Arc<str>, bool), MediaState>,
    pub(super) blurs: FxHashMap<Arc<str>, Arc<RenderImage>>,
}

impl MediaCache {
    pub fn get(&self, key: &Arc<str>, thumbnail: bool) -> Option<&MediaState> {
        self.entries.get(&(key.clone(), thumbnail))
    }

    pub fn best(&self, key: &Arc<str>) -> Option<ImageSource> {
        self.ready(key).next().map(|(_, image)| image)
    }

    pub fn ready(&self, key: &Arc<str>) -> impl Iterator<Item = (bool, ImageSource)> {
        [false, true]
            .into_iter()
            .filter_map(|thumbnail| match self.get(key, thumbnail) {
                Some(MediaState::Ready(image)) => Some((thumbnail, image.clone())),
                _ => None,
            })
    }

    fn blur(&mut self, key: &Arc<str>, hash: &str) {
        if self.blurs.contains_key(key) {
            return;
        }
        let image = kova_core::decode_blurhash(hash, BLUR_SIZE, BLUR_SIZE)
            .and_then(|pixels| image::RgbaImage::from_raw(BLUR_SIZE, BLUR_SIZE, pixels));
        if let Some(mut image) = image {
            for pixel in image.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            self.blurs
                .insert(key.clone(), Arc::new(RenderImage::new([Frame::new(image)])));
        }
    }

    fn drop_blur(&mut self, key: &Arc<str>, cx: &mut App) {
        if let Some(blur) = self.blurs.remove(key) {
            cx.drop_image(blur, None);
        }
    }

    pub fn forget_failed(&mut self) {
        self.entries
            .retain(|_, state| !matches!(state, MediaState::Failed));
    }

    pub fn clear(&mut self, cx: &mut App) {
        for (_, blur) in self.blurs.drain() {
            cx.drop_image(blur, None);
        }
        for (_, state) in self.entries.drain() {
            if let MediaState::Ready(image) = state {
                release(image, cx);
            }
        }
    }
}

pub fn release(image: ImageSource, cx: &mut App) {
    match image {
        ImageSource::Render(image) => cx.drop_image(image, None),
        image => image.remove_asset(cx),
    }
}

pub fn image_format(bytes: &[u8]) -> Option<ImageFormat> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some(ImageFormat::Png),
        [0xff, 0xd8, 0xff, ..] => Some(ImageFormat::Jpeg),
        [b'G', b'I', b'F', b'8', ..] => Some(ImageFormat::Gif),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some(ImageFormat::Webp),
        _ => None,
    }
}

fn decode_heic(bytes: &[u8], (width, height): (u32, u32)) -> Option<Arc<RenderImage>> {
    if !kova_core::is_heic(bytes) {
        return None;
    }
    let image = kova_core::decode_heic(bytes)?;
    let image = if image.width() > width || image.height() > height {
        image.resize(width, height, FilterType::Triangle)
    } else {
        image
    };
    let mut image = image.into_rgba8();
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(image)])))
}

impl ChatView {
    pub fn request_media(&mut self, range: Range<usize>) {
        for index in range {
            let Some(Row::Message(message)) = self.row_at(index) else {
                continue;
            };
            if let Content::Gallery(gallery) = &message.content {
                let wanted: Vec<(MediaRef, bool)> =
                    gallery.slides().filter_map(SlideMedia::thumbnail).collect();
                for (media, thumbnail) in wanted {
                    self.request_one(media, thumbnail, None);
                }
                continue;
            }
            let (media, thumbnail, blurhash) = match &message.content {
                Content::Image {
                    media,
                    animated,
                    blurhash,
                    ..
                } => (media.clone(), !animated, blurhash.clone()),
                Content::Video(video) => match &video.poster {
                    Some(poster) => (poster.clone(), true, None),
                    None => continue,
                },
                _ => continue,
            };
            self.request_one(media, thumbnail, blurhash);
        }
    }

    fn request_one(&mut self, media: MediaRef, thumbnail: bool, blurhash: Option<Arc<str>>) {
        if media.hidden {
            return;
        }
        if let Entry::Vacant(entry) = self.media.entries.entry((media.key.clone(), thumbnail)) {
            entry.insert(MediaState::Loading);
            if let Some(hash) = blurhash {
                self.media.blur(&media.key, &hash);
            }
            self.client.load_media(media, thumbnail);
        }
    }

    pub fn media_loaded(
        &mut self,
        key: Arc<str>,
        thumbnail: bool,
        bytes: Option<Arc<[u8]>>,
        cx: &mut Context<Self>,
    ) {
        self.media.drop_blur(&key, cx);
        if self.media.get(&key, thumbnail).is_none() {
            return;
        }
        let Some(bytes) = bytes else {
            self.media
                .entries
                .insert((key, thumbnail), MediaState::Failed);
            cx.notify();
            return;
        };
        if let Some(format) = image_format(&bytes) {
            let image = Image::from_bytes(format, bytes.to_vec());
            self.media.entries.insert(
                (key, thumbnail),
                MediaState::Ready(ImageSource::Image(Arc::new(image))),
            );
            cx.notify();
            return;
        }
        let limit = if thumbnail {
            HEIC_THUMBNAIL_SIZE
        } else {
            HEIC_FULL_SIZE
        };
        let decoded = cx.background_spawn(async move { decode_heic(&bytes, limit) });
        cx.spawn(async move |this, cx| {
            let image = decoded.await;
            let _ = this.update(cx, |this, cx| {
                let state = image.map_or(MediaState::Failed, |image| {
                    MediaState::Ready(ImageSource::Render(image))
                });
                this.media.entries.insert((key, thumbnail), state);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_formats_are_sniffed_from_magic_bytes() {
        assert_eq!(image_format(b"GIF89a"), Some(ImageFormat::Gif));
        assert_eq!(
            image_format(b"RIFF\0\0\0\0WEBPVP8"),
            Some(ImageFormat::Webp)
        );
        assert_eq!(image_format(b"hello"), None);
    }
}
