use kova_platform::clock::Instant;
use std::sync::Arc;

use crate::zoom::{px, unzoom};
use gpui::{
    AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, ObjectFit, SharedString, Window,
    canvas, div, prelude::*, rgb,
};
use kova_core::{Gif, GifCommand};

use crate::{
    icons, theme,
    ui::{check_box, picture, tooltip},
};

use super::{GifBrowser, View, layout::Masonry, player::Player, previews::Preview};

pub const PADDING: f32 = 12.0;
const GAP: f32 = 8.0;
const PREFETCH_DISTANCE: f32 = 400.0;
const LOAD_MORE_DISTANCE: f32 = 600.0;
const BADGE_SIZE: f32 = 24.0;
const BADGE_INSET: f32 = 4.0;
const TAG_PADDING: f32 = 4.0;
const TAG_LIMIT: usize = 3;

impl GifBrowser {
    pub(super) fn render_grid(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.layout_dirty && self.viewport.0 > 0.0 {
            self.layout = Masonry::compute(
                self.items.iter().map(|gif| (gif.width, gif.height)),
                self.viewport.0 - 2.0 * PADDING,
                f32::from(self.tile_size),
                GAP,
            );
            self.layout_dirty = false;
        }
        let entity = cx.entity().downgrade();
        let known = self.viewport;
        let probe = canvas(
            move |bounds, _, cx| {
                let size = (unzoom(bounds.size.width), unzoom(bounds.size.height));
                if size != known {
                    cx.defer(move |cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.viewport = size;
                            this.layout_dirty = true;
                            cx.notify();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let content = if self.items.is_empty() {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::MUTED))
                .child(self.empty_text())
                .into_any_element()
        } else {
            let tiles = self.render_tiles(window, cx);
            div()
                .id("gif-grid")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(self.layout.height + 2.0 * PADDING))
                        .children(tiles),
                )
                .into_any_element()
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(probe)
            .child(content)
            .into_any_element()
    }

    pub(super) fn preview_loaded(
        &mut self,
        src: Arc<str>,
        bytes: Option<Arc<[u8]>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.previews.is_wanted(&src) {
            self.previews.forget(&src);
            return;
        }
        let Some(bytes) = bytes else {
            self.previews.insert(&src, None);
            return;
        };
        let width = self
            .layout
            .rects
            .first()
            .map_or(f32::from(self.tile_size), |rect| rect.width);
        let width = (width * crate::zoom::factor() * window.scale_factor()).ceil() as u32;
        cx.spawn(async move |this, cx| {
            let player = cx
                .background_executor()
                .spawn(async move { Player::start(bytes, width) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.previews.insert(&src, player);
                cx.notify();
            });
        })
        .detach();
    }

    fn render_tiles(&mut self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.layout.rects.len() != self.items.len() {
            return Vec::new();
        }
        let top = -unzoom(self.scroll.offset().y) - PADDING;
        let bottom = top + self.viewport.1;
        if self.view == View::Klipy && bottom + LOAD_MORE_DISTANCE > self.layout.height {
            self.klipy_load_more();
        }
        self.previews.begin_frame();
        let nearby: Vec<usize> = self
            .layout
            .visible(top - PREFETCH_DISTANCE..bottom + PREFETCH_DISTANCE)
            .collect();
        for index in nearby {
            let gif = &self.items[index];
            if !gif.unavailable && self.previews.request(&gif.src) {
                self.client.gifs(GifCommand::LoadPreview(gif.src.clone()));
            }
        }
        let visible: Vec<usize> = self.layout.visible(top..bottom).collect();
        self.play(&visible, window, cx);
        visible
            .into_iter()
            .map(|index| self.render_tile(index, cx))
            .collect()
    }

    fn play(&mut self, visible: &[usize], window: &Window, cx: &mut Context<Self>) {
        self.next_frame = None;
        if !window.is_window_active() || cx.reduce_motion() {
            return;
        }
        let now = Instant::now();
        let due = visible
            .iter()
            .filter_map(|index| self.previews.advance(&self.items[*index].src, now))
            .min();
        self.next_frame = due.map(|due| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(due - now).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
        });
    }

    fn render_tile(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let gif = self.items[index].clone();
        let rect = self.layout.rects[index];
        let favorite = self.library.favorite(&gif.url).is_some();
        let selected = self
            .selection
            .as_ref()
            .map(|selection| selection.contains_key(&gif.url));
        let highlighted = self.focused == Some(index) || selected == Some(true);
        let note = storage_note(&gif);
        let mut tags = self.tile_tags(&gif);
        tags.extend(note.map(|(label, _)| label.into()));
        let content = match self.previews.get(&gif.src) {
            Some(Preview::Ready(player)) => picture(player.shown(), ObjectFit::Cover)
                .rounded(px(theme::RADIUS))
                .into_any_element(),
            Some(Preview::Failed) => placeholder("No preview"),
            _ if gif.unavailable => placeholder("Unavailable"),
            _ => div().into_any_element(),
        };
        div()
            .id(("gif-tile", index))
            .absolute()
            .left(px(PADDING + rect.x))
            .top(px(PADDING + rect.y))
            .w(px(rect.width))
            .h(px(rect.height))
            .overflow_hidden()
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::FIELD))
            .cursor_pointer()
            .when(highlighted, |tile| {
                tile.border_2().border_color(rgb(theme::TEXT_BRIGHT))
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let modifiers = event.modifiers();
                this.activate(index, modifiers.shift, modifiers.control, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    this.tag_from_menu(index, event.position, window, cx)
                }),
            )
            .when_some(note, |tile, (_, text)| tile.tooltip(tooltip(text)))
            .child(content)
            .child(star(index, favorite, gif, cx))
            .when_some(selected, |tile, selected| tile.child(check(selected)))
            .when(!tags.is_empty(), |tile| {
                tile.child(
                    div()
                        .absolute()
                        .left(px(BADGE_INSET))
                        .bottom(px(BADGE_INSET))
                        .right(px(BADGE_INSET))
                        .flex()
                        .flex_wrap()
                        .gap(px(BADGE_INSET))
                        .children(tags.into_iter().map(|tag| {
                            div()
                                .px(px(TAG_PADDING))
                                .rounded(px(theme::RADIUS))
                                .bg(rgb(theme::BACKGROUND))
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .child(tag)
                        })),
                )
            })
            .into_any_element()
    }

    fn tile_tags(&self, gif: &Gif) -> Vec<SharedString> {
        let tags = self.library.tags_of(&gif.url);
        let mut names: Vec<SharedString> = tags
            .iter()
            .take(TAG_LIMIT)
            .map(|tag| SharedString::from(self.library.tags[usize::from(*tag)].clone()))
            .collect();
        if tags.len() > TAG_LIMIT {
            names.push(format!("+{}", tags.len() - TAG_LIMIT).into());
        }
        names
    }

    fn empty_text(&self) -> SharedString {
        match self.view {
            View::Klipy => match (&self.klipy.error, self.klipy.loading) {
                (Some(error), _) => error.clone(),
                (None, true) => "Loading".into(),
                (None, false) => "No GIFs found.".into(),
            },
            _ if !self.query.is_empty() || self.active_tag.is_some() || self.untagged => {
                "No GIFs match.".into()
            }
            View::Favorites => "No favorite GIFs yet. Star a GIF to add it here.".into(),
            View::Recent => "GIFs you send show up here.".into(),
        }
    }
}

fn storage_note(gif: &Gif) -> Option<(&'static str, &'static str)> {
    if gif.is_on_this_device_only() {
        Some((
            "This device only",
            "Only on this device. It is gone when you log out.",
        ))
    } else if gif.is_unencrypted_copy() {
        Some((
            "Not encrypted",
            "An older version of Kova uploaded this without encryption. Remove it and add it again to keep it private. The uploaded file stays on the homeserver.",
        ))
    } else {
        None
    }
}

fn placeholder(text: &'static str) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(text)
        .into_any_element()
}

fn star(index: usize, favorite: bool, gif: Gif, cx: &mut Context<GifBrowser>) -> AnyElement {
    div()
        .id(("gif-star", index))
        .absolute()
        .top(px(BADGE_INSET))
        .right(px(BADGE_INSET))
        .size(px(BADGE_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::BACKGROUND))
        .text_color(rgb(if favorite {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_SECONDARY
        }))
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.toggle_favorite(gif.clone());
        }))
        .child(if favorite {
            icons::STAR
        } else {
            icons::STAR_OUTLINE
        })
        .into_any_element()
}

fn check(selected: bool) -> AnyElement {
    check_box(selected)
        .absolute()
        .top(px(BADGE_INSET))
        .left(px(BADGE_INSET))
        .into_any_element()
}
