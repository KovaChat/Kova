use std::{path::PathBuf, sync::Arc};

use crate::zoom::{px, unzoom};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseMoveEvent,
    Pixels, Point, RenderImage, ScrollEvent, Window, anchored, deferred, div, img, point,
    prelude::*, rgb, rgba,
};
use kova_core::{Crop, PictureSlot};

use crate::{
    avatar::cache,
    skeleton, theme,
    ui::{ButtonKind, button, dialog, dialog_layer},
};

const AVATAR_FRAME: f32 = 280.0;
const BANNER_FRAME: (f32, f32) = (420.0, 140.0);
const DISPLAY_SIDE: u32 = 2048;
const MAX_ZOOM: f32 = 5.0;
const ZOOM_STEP: f32 = 1.25;
const WHEEL_ZOOM: f32 = 0.002;
const KEY_PAN: f32 = 0.02;
const GAP: f32 = 8.0;
const SCRIM: u32 = 0x000000b3;
const LAYER: usize = 4;

pub enum Cropped {
    Done(PictureSlot, PathBuf, Crop),
    Cancelled,
    Failed,
}

struct Picture {
    image: Arc<RenderImage>,
    width: f32,
    height: f32,
}

pub struct Cropper {
    slot: PictureSlot,
    path: PathBuf,
    picture: Option<Picture>,
    zoom: f32,
    center: Point<f32>,
    last: Option<Point<Pixels>>,
    focus: FocusHandle,
    focused: bool,
}

impl EventEmitter<Cropped> for Cropper {}

impl Focusable for Cropper {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

struct Placed {
    scale: f32,
    origin: Point<f32>,
    crop: Crop,
}

impl Cropper {
    pub fn new(slot: PictureSlot, path: PathBuf, cx: &mut Context<Self>) -> Self {
        let read = path.clone();
        let decoded =
            cx.background_spawn(async move { decode(&kova_platform::fs::read(read).ok()?) });
        cx.spawn(async move |this, cx| {
            let picture = decoded.await;
            this.update(cx, |this, cx| match picture {
                Some(picture) => {
                    this.picture = Some(picture);
                    cx.notify();
                }
                None => cx.emit(Cropped::Failed),
            })
        })
        .detach();
        Self {
            slot,
            path,
            picture: None,
            zoom: 1.0,
            center: point(0.5, 0.5),
            last: None,
            focus: cx.focus_handle(),
            focused: false,
        }
    }

    fn frame(&self) -> (f32, f32) {
        match self.slot {
            PictureSlot::Avatar => (AVATAR_FRAME, AVATAR_FRAME),
            PictureSlot::Banner => BANNER_FRAME,
        }
    }

    fn place(&self, picture: &Picture) -> Placed {
        let (frame_width, frame_height) = self.frame();
        let (width, height) = (picture.width, picture.height);
        let scale = (frame_width / width).max(frame_height / height) * self.zoom;
        let (seen_width, seen_height) = (frame_width / scale, frame_height / scale);
        let start = |center: f32, seen: f32, total: f32| {
            (center * total - seen / 2.0).clamp(0.0, (total - seen).max(0.0))
        };
        let origin = point(
            start(self.center.x, seen_width, width),
            start(self.center.y, seen_height, height),
        );
        Placed {
            scale,
            origin,
            crop: Crop {
                x: origin.x / width,
                y: origin.y / height,
                width: seen_width / width,
                height: seen_height / height,
            },
        }
    }

    fn settle(&mut self) {
        let Some(picture) = &self.picture else {
            return;
        };
        let crop = self.place(picture).crop;
        self.center = point(crop.x + crop.width / 2.0, crop.y + crop.height / 2.0);
    }

    fn pan(&mut self, by: Point<f32>, cx: &mut Context<Self>) {
        self.center = point(self.center.x + by.x, self.center.y + by.y);
        self.settle();
        cx.notify();
    }

    fn zoom(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
        self.settle();
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.last = None;
            return;
        }
        let Some(picture) = &self.picture else {
            return;
        };
        let scale = self.place(picture).scale;
        let (width, height) = (picture.width, picture.height);
        if let Some(last) = self.last.replace(event.position) {
            let moved = event.position - last;
            self.pan(
                point(
                    -unzoom(moved.x) / scale / width,
                    -unzoom(moved.y) / scale / height,
                ),
                cx,
            );
        }
    }

    fn wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let lines = event.delta.pixel_delta(window.line_height()).y;
        self.zoom(1.0 + f32::from(lines) * WHEEL_ZOOM, cx);
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let by = match event.keystroke.key.as_str() {
            "left" => point(-KEY_PAN, 0.0),
            "right" => point(KEY_PAN, 0.0),
            "up" => point(0.0, -KEY_PAN),
            "down" => point(0.0, KEY_PAN),
            "escape" => return cx.emit(Cropped::Cancelled),
            _ => return,
        };
        self.pan(by, cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if let Some(picture) = &self.picture {
            let crop = self.place(picture).crop;
            cx.emit(Cropped::Done(self.slot, self.path.clone(), crop));
        }
    }
}

fn decode(bytes: &[u8]) -> Option<Picture> {
    let image = kova_core::decode_upright(bytes)?.thumbnail(DISPLAY_SIDE, DISPLAY_SIDE);
    let (width, height) = (image.width(), image.height());
    Some(Picture {
        image: cache::fill(image, width, height),
        width: width as f32,
        height: height as f32,
    })
}

impl Render for Cropper {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focused {
            self.focused = true;
            window.focus(&self.focus, cx);
        }
        let (frame_width, frame_height) = self.frame();
        let shown = self.picture.as_ref().map(|picture| {
            let placed = self.place(picture);
            img(picture.image.clone())
                .absolute()
                .left(px(-placed.origin.x * placed.scale))
                .top(px(-placed.origin.y * placed.scale))
                .w(px(picture.width * placed.scale))
                .h(px(picture.height * placed.scale))
        });
        let loading = shown.is_none();
        let frame = div()
            .id("crop-frame")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .w(px(frame_width))
            .h(px(frame_height))
            .overflow_hidden()
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::FIELD))
            .cursor_grab()
            .on_mouse_move(cx.listener(|this, event, _, cx| this.drag(event, cx)))
            .on_scroll(cx.listener(|this, event, window, cx| this.wheel(event, window, cx)))
            .when(loading, |this| this.child(skeleton::spinner(cx)))
            .children(shown);
        let buttons = div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(
                button("crop-zoom-out", "Zoom out", ButtonKind::Quiet)
                    .tab_index(0)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(1.0 / ZOOM_STEP, cx))),
            )
            .child(
                button("crop-zoom-in", "Zoom in", ButtonKind::Quiet)
                    .tab_index(0)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(ZOOM_STEP, cx))),
            )
            .child(div().flex_1())
            .child(
                button("crop-cancel", "Cancel", ButtonKind::Quiet)
                    .tab_index(0)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Cropped::Cancelled))),
            )
            .child(
                button("crop-save", "Save", ButtonKind::Primary)
                    .tab_index(0)
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            );
        let body = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(GAP * 2.0))
            .child(frame)
            .child(div().w_full().child(buttons))
            .into_any_element();
        let title = match self.slot {
            PictureSlot::Avatar => "Crop your picture",
            PictureSlot::Banner => "Crop your banner",
        };
        deferred(
            anchored().position(point(px(0.0), px(0.0))).child(
                dialog_layer("crop-backdrop")
                    .relative()
                    .w(window.viewport_size().width)
                    .h(window.viewport_size().height)
                    .bg(rgba(SCRIM))
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(|this, event, _, cx| this.key(event, cx)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(dialog(
                        title,
                        "Drag to move it, scroll to zoom. Arrow keys move it too.",
                        body,
                    )),
            ),
        )
        .with_priority(LAYER)
    }
}
