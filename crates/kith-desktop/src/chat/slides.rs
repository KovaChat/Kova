use std::rc::Rc;

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, FocusHandle, KeyBinding, SharedString, Window, actions, div,
    prelude::*, rgb,
};
use kith_core::MediaRef;

use crate::{icons, theme, ui::icon_button};

use super::{
    ChatView,
    player::{Spot, VideoInfo},
};

const CONTEXT: &str = "Slides";
const BOTTOM: f32 = 48.0;
const GAP: f32 = 12.0;
const PADDING: f32 = 4.0;

actions!(slides, [NextSlide, PreviousSlide]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("right", NextSlide, Some(CONTEXT)),
        KeyBinding::new("left", PreviousSlide, Some(CONTEXT)),
    ]);
}

#[derive(Clone)]
pub enum SlideMedia {
    Picture {
        media: MediaRef,
        name: SharedString,
        size: Option<(u32, u32)>,
        animated: bool,
    },
    Video(Rc<VideoInfo>),
}

impl SlideMedia {
    pub fn thumbnail(&self) -> Option<(MediaRef, bool)> {
        match self {
            Self::Picture {
                media, animated, ..
            } => Some((media.clone(), !animated)),
            Self::Video(video) => Some((video.poster.clone()?, true)),
        }
    }
}

#[derive(Clone)]
pub struct Slide {
    pub spot: Spot,
    pub media: SlideMedia,
}

pub struct Slides {
    slides: Vec<Slide>,
    at: usize,
    pub focus: FocusHandle,
}

impl ChatView {
    pub fn open_slides(
        &mut self,
        slides: Vec<Slide>,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.slides = Some(Slides {
            slides,
            at,
            focus: cx.focus_handle(),
        });
        self.show_slide(window, cx);
    }

    fn show_slide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(slide) = self
            .slides
            .as_ref()
            .and_then(|slides| slides.slides.get(slides.at))
            .cloned()
        else {
            return;
        };
        if self.close_fullscreen(cx) {
            self.stop_player();
        }
        self.viewer = None;
        match slide.media {
            SlideMedia::Picture { media, size, .. } => {
                self.open_viewer(media, size, Some(slide.spot), None, cx);
            }
            SlideMedia::Video(video) => self.play_fullscreen(&video, slide.spot, window, cx),
        }
        cx.notify();
    }

    fn step_slides(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(slides) = &mut self.slides else {
            return;
        };
        let next = if forward {
            slides.at + 1
        } else {
            slides.at.wrapping_sub(1)
        };
        if next < slides.slides.len() {
            slides.at = next;
            self.show_slide(window, cx);
        }
    }

    pub fn advance_slides(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(slides) = &self.slides else {
            return;
        };
        if self.is_viewing() || self.is_playing_fullscreen() {
            if !slides.focus.is_focused(window) {
                let focus = slides.focus.clone();
                window.focus(&focus, cx);
            }
        } else {
            self.slides = None;
            self.refocus_composer = true;
        }
    }

    pub fn render_slides(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let slides = self.slides.as_ref()?;
        let count = slides.slides.len();
        let place: SharedString = format!("{} / {count}", slides.at + 1).into();
        let arrow = |id: &'static str, icon, label, forward, shown: bool| {
            icon_button(id, icon, label)
                .when(!shown, |this| this.invisible())
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.step_slides(forward, window, cx);
                }))
        };
        Some(
            div()
                .track_focus(&slides.focus)
                .key_context(CONTEXT)
                .on_action(cx.listener(|this, _: &NextSlide, window, cx| {
                    this.step_slides(true, window, cx);
                }))
                .on_action(cx.listener(|this, _: &PreviousSlide, window, cx| {
                    this.step_slides(false, window, cx);
                }))
                .absolute()
                .bottom(px(BOTTOM))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .when(count > 1, |this| {
                    this.child(
                        div()
                            .id("slides")
                            .occlude()
                            .flex()
                            .items_center()
                            .gap(px(GAP))
                            .p(px(PADDING))
                            .rounded(px(theme::PANEL_RADIUS))
                            .bg(rgb(theme::SURFACE))
                            .text_color(rgb(theme::TEXT))
                            .child(arrow(
                                "slide-back",
                                icons::CHEVRON_LEFT,
                                "Previous (Left)",
                                false,
                                slides.at > 0,
                            ))
                            .child(place)
                            .child(arrow(
                                "slide-on",
                                icons::CHEVRON_RIGHT,
                                "Next (Right)",
                                true,
                                slides.at + 1 < count,
                            )),
                    )
                })
                .into_any_element(),
        )
    }
}
