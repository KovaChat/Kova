use std::sync::Arc;

use gpui::{App, AppContext, BorrowAppContext, Img, ObjectFit, RenderImage};
use kova_core::MediaRef;
use rustc_hash::FxHashMap;

use crate::{avatar::cache, ui::picture};

use super::{ProfileStore, card};

pub const HEIGHT: f32 = card::WIDTH / RATIO;
pub const RATIO: f32 = 3.0;
const PIXEL_WIDTH: u32 = 900;
const PIXEL_HEIGHT: u32 = 300;

enum State {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

#[derive(Default)]
pub struct Banners(FxHashMap<Arc<str>, State>);

impl Banners {
    pub fn render(&self, media: &MediaRef) -> Option<Img> {
        match self.0.get(&media.key)? {
            State::Ready(image) => Some(picture(image.clone(), ObjectFit::Cover)),
            State::Loading | State::Failed => None,
        }
    }

    fn is_loading(&self, key: &Arc<str>) -> bool {
        matches!(self.0.get(key), Some(State::Loading))
    }
}

pub fn sync(cx: &mut App) {
    let dropped = cx.update_global::<ProfileStore, _>(|store, _| {
        let shown = store
            .card
            .as_ref()
            .and_then(|card| card.view.banner.clone());
        let own = store.own.as_ref().and_then(|own| own.banner.clone());
        let wanted: Vec<MediaRef> = shown.into_iter().chain(own).collect();
        let dropped: Vec<State> = store
            .banners
            .0
            .extract_if(|key, _| !wanted.iter().any(|media| media.key == *key))
            .map(|(_, state)| state)
            .collect();
        for media in wanted {
            if matches!(store.banners.0.get(&media.key), None | Some(State::Failed)) {
                store.banners.0.insert(media.key.clone(), State::Loading);
                store.client.load_media(media, true);
            }
        }
        dropped
    });
    release(dropped, cx);
}

pub fn clear(cx: &mut App) {
    let dropped = cx.update_global::<ProfileStore, _>(|store, _| {
        store.banners.0.drain().map(|(_, state)| state).collect()
    });
    release(dropped, cx);
}

pub fn loaded(key: &Arc<str>, bytes: Option<Arc<[u8]>>, cx: &mut App) {
    if !cx.global::<ProfileStore>().banners.is_loading(key) {
        return;
    }
    let key = key.clone();
    let decoded = cx.background_spawn(async move { decode(&bytes?) });
    cx.spawn(async move |cx| {
        let image = decoded.await;
        cx.update(|cx| finish(key, image, cx));
    })
    .detach();
}

fn finish(key: Arc<str>, image: Option<Arc<RenderImage>>, cx: &mut App) {
    cx.update_global::<ProfileStore, _>(|store, _| {
        if store.banners.is_loading(&key) {
            let state = image.map_or(State::Failed, State::Ready);
            store.banners.0.insert(key, state);
        }
    });
}

fn release(dropped: Vec<State>, cx: &mut App) {
    for state in dropped {
        if let State::Ready(image) = state {
            cx.drop_image(image, None);
        }
    }
}

fn decode(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let image = if kova_core::is_heic(bytes) {
        kova_core::decode_heic(bytes)?
    } else {
        image::load_from_memory(bytes).ok()?
    };
    Some(cache::fill(image, PIXEL_WIDTH, PIXEL_HEIGHT))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{ImageFormat, RgbImage};

    use super::*;

    #[test]
    fn pictures_of_any_shape_are_cut_to_the_size_of_a_banner() {
        for (width, height) in [(2000, 100), (50, 4000), (1800, 600)] {
            let mut png = Cursor::new(Vec::new());
            RgbImage::new(width, height)
                .write_to(&mut png, ImageFormat::Png)
                .unwrap();
            let size = decode(png.get_ref()).unwrap().size(0);
            assert_eq!(size.width.0 as u32, PIXEL_WIDTH);
            assert_eq!(size.height.0 as u32, PIXEL_HEIGHT);
        }
        assert!(decode(b"not a picture").is_none());
    }
}
