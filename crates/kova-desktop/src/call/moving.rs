use std::{cell::RefCell, rc::Rc};

use gpui::{AnyElement, App, Bounds, ContentMask, Pixels, SharedString, canvas, prelude::*};
use rustc_hash::FxHashMap;

use crate::motion::{Glide, TILES_MOVE, between};

type Places = FxHashMap<SharedString, Bounds<Pixels>>;
type Slots = FxHashMap<SharedString, (Bounds<Pixels>, ContentMask<Pixels>)>;

pub struct Moving {
    from: Rc<Places>,
    drawn: Rc<RefCell<Places>>,
    slots: Rc<RefCell<Slots>>,
    glide: Glide,
}

impl Default for Moving {
    fn default() -> Self {
        Self {
            from: Rc::default(),
            drawn: Rc::default(),
            slots: Rc::default(),
            glide: Glide::resting(1.0),
        }
    }
}

impl Moving {
    pub fn start(&mut self, cx: &App) {
        self.from = Rc::new(self.drawn.borrow().clone());
        if !self.from.is_empty() {
            self.glide = Glide::new(0.0, 1.0, TILES_MOVE, cx);
        }
    }

    pub fn finish(&mut self) {
        self.glide = Glide::resting(1.0);
    }

    pub fn is_moving(&self) -> bool {
        self.glide.is_moving()
    }

    pub fn opacity(&self, key: &SharedString) -> f32 {
        if self.from.contains_key(key) {
            1.0
        } else {
            self.glide.value()
        }
    }

    pub fn slot(&self, key: SharedString) -> AnyElement {
        let slots = self.slots.clone();
        canvas(
            move |bounds, window, _| {
                slots
                    .borrow_mut()
                    .insert(key, (bounds, window.content_mask()));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    pub fn draw(&self, tiles: Vec<(SharedString, AnyElement)>) -> AnyElement {
        let (from, drawn, slots) = (self.from.clone(), self.drawn.clone(), self.slots.clone());
        let progress = self.is_moving().then(|| self.glide.value());
        canvas(
            move |area, window, cx| {
                let slots = std::mem::take(&mut *slots.borrow_mut());
                let mut drawn = drawn.borrow_mut();
                drawn.clear();
                let mut shown = Vec::with_capacity(tiles.len());
                for (key, mut tile) in tiles {
                    let Some((slot, visible)) = slots.get(&key).cloned() else {
                        continue;
                    };
                    let (bounds, mask) = match progress {
                        Some(progress) => {
                            let start = from.get(&key).copied().unwrap_or(slot);
                            (between(start, slot, progress), ContentMask { bounds: area })
                        }
                        None => (slot, visible),
                    };
                    window.with_content_mask(Some(mask), |window| {
                        tile.layout_as_root(bounds.size.into(), window, cx);
                        tile.prepaint_at(bounds.origin, window, cx);
                    });
                    drawn.insert(key, bounds);
                    shown.push((tile, mask));
                }
                shown
            },
            |_, shown, window, cx| {
                for (mut tile, mask) in shown {
                    window.with_content_mask(Some(mask), |window| tile.paint(window, cx));
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
        .into_any_element()
    }
}
