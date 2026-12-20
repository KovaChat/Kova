pub mod cache;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::zoom::px;
use gpui::{AnyElement, FontWeight, ObjectFit, RenderImage, SharedString, div, prelude::*, rgb};
use kith_core::{Client, MediaRef};

use crate::{theme, ui::picture};
use cache::{Cache, State};

const SPACE_TAG_LENGTH: usize = 2;
const TAG_SCALE: f32 = 0.35;
const SQUARE_RADIUS_SHARE: f32 = 0.25;

static ROUND: AtomicBool = AtomicBool::new(false);

pub fn set_round(round: bool) {
    ROUND.store(round, Ordering::Relaxed);
}

pub fn radius(size: f32) -> f32 {
    if ROUND.load(Ordering::Relaxed) {
        size / 2.0
    } else {
        square_radius(size)
    }
}

pub fn square_radius(size: f32) -> f32 {
    (size * SQUARE_RADIUS_SHARE).min(theme::PANEL_RADIUS)
}

#[derive(Clone)]
pub struct Avatar {
    media: Option<MediaRef>,
    tag: Option<SharedString>,
    color: u32,
}

impl Avatar {
    pub fn new(id: &str, media: Option<MediaRef>) -> Self {
        Self {
            media,
            tag: None,
            color: theme::sender_color(id),
        }
    }

    pub fn space(name: &str, media: Option<MediaRef>) -> Self {
        Self {
            media,
            tag: Some(space_tag(name)),
            color: theme::FIELD,
        }
    }

    pub fn media(&self) -> Option<&MediaRef> {
        self.media.as_ref()
    }
}

pub struct Avatars {
    client: Rc<Client>,
    cache: RefCell<Cache>,
    scale_factor: Cell<f32>,
}

impl Avatars {
    pub fn new(client: Rc<Client>) -> Self {
        Self {
            client,
            cache: RefCell::default(),
            scale_factor: Cell::new(1.0),
        }
    }

    pub fn set_scale_factor(&self, scale_factor: f32) {
        self.scale_factor.set(scale_factor);
    }

    pub fn loaded(&self, key: Arc<str>, size: u32, bytes: Option<&[u8]>) -> Vec<Arc<RenderImage>> {
        let mut cache = self.cache.borrow_mut();
        if !cache.is_loading(&key, size) {
            return Vec::new();
        }
        let image = bytes.and_then(|bytes| cache::decode(bytes, size));
        cache.finish(key, size, image)
    }

    pub fn render(&self, avatar: &Avatar, size: f32) -> AnyElement {
        let radius = match avatar.tag {
            Some(_) => square_radius(size),
            None => radius(size),
        };
        self.render_tile(avatar, size, radius, None)
    }

    pub fn forget_failed(&self) {
        self.cache.borrow_mut().forget_failed();
    }

    pub fn render_tile(
        &self,
        avatar: &Avatar,
        size: f32,
        radius: f32,
        fill: Option<u32>,
    ) -> AnyElement {
        let radius = px(radius);
        let frame = div()
            .relative()
            .flex_none()
            .overflow_hidden()
            .size(px(size))
            .rounded(radius);
        match avatar
            .media
            .as_ref()
            .and_then(|media| self.image(media, size))
        {
            Some(image) => frame
                .child(picture(image, ObjectFit::Cover).rounded(radius))
                .into_any_element(),
            None => frame
                .bg(rgb(fill.unwrap_or(avatar.color)))
                .when_some(avatar.tag.clone(), |this, tag| {
                    this.flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(size * TAG_SCALE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tag)
                })
                .into_any_element(),
        }
    }

    fn image(&self, media: &MediaRef, size: f32) -> Option<Arc<RenderImage>> {
        let pixels = cache::thumbnail_size(size * crate::zoom::factor(), self.scale_factor.get());
        let mut cache = self.cache.borrow_mut();
        match cache.touch(&media.key, pixels) {
            Some(State::Ready(image)) => Some(image.clone()),
            Some(State::Loading | State::Failed) => None,
            None => {
                cache.start(media.key.clone(), pixels);
                self.client.load_avatar(media.clone(), pixels);
                None
            }
        }
    }
}

fn space_tag(name: &str) -> SharedString {
    let letters = |word: &str| -> Vec<char> {
        word.chars()
            .filter(|character| character.is_alphanumeric())
            .collect()
    };
    let words: Vec<Vec<char>> = name
        .split_whitespace()
        .map(letters)
        .filter(|word| !word.is_empty())
        .collect();
    let picked: Vec<char> = match words.as_slice() {
        [word] => word.clone(),
        words => words.iter().map(|word| word[0]).collect(),
    };
    picked
        .into_iter()
        .take(SPACE_TAG_LENGTH)
        .flat_map(char::to_uppercase)
        .collect::<String>()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_tags_use_two_words_or_the_first_two_letters() {
        assert_eq!(space_tag("My Cool Server").as_ref(), "MC");
        assert_eq!(space_tag("#general").as_ref(), "GE");
        assert_eq!(space_tag("").as_ref(), "");
    }
}
