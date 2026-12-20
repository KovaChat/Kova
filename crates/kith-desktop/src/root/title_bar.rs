use std::time::Duration;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, CursorStyle, Decorations, Div, EventEmitter, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, ResizeEdge, SharedString, Stateful, Task, Tiling, Window,
    WindowControlArea, canvas, div, prelude::*, rgb,
};

use kith_core::Work;

use crate::{chat::player::duration_label, icons, logo, skeleton, theme, ui::tooltip};

const HEIGHT: f32 = 32.0;
const PADDING: f32 = 14.0;
const TRAFFIC_LIGHTS_WIDTH: f32 = 78.0;
const WORDMARK_HEIGHT: f32 = 20.0;
const BUTTON_WIDTH: f32 = 44.0;
const SIGN_SIZE: f32 = 10.0;
const CLOSE_SIZE: f32 = 15.0;
const GAP: f32 = 8.0;
const EDGE: f32 = 4.0;
const CORNER: f32 = 10.0;
const WORKING_SIZE: f32 = 14.0;
const TICK: Duration = Duration::from_secs(1);
const SHOW_TIME_AFTER_MS: u64 = 5_000;

pub struct CloseWindow;
pub struct CancelWork;

#[derive(Default)]
pub struct TitleBar {
    pressed: bool,
    working: Option<Work>,
    ticking: Option<Task<()>>,
}

impl TitleBar {
    pub fn set_working(&mut self, working: Option<Work>, cx: &mut Context<Self>) {
        self.ticking = working.is_some().then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            })
        });
        self.working = working;
        cx.notify();
    }

    fn release(&mut self, cx: &mut Context<Self>) -> bool {
        let pressed = std::mem::take(&mut self.pressed);
        if pressed {
            cx.notify();
        }
        pressed
    }
}

impl EventEmitter<CloseWindow> for TitleBar {}
impl EventEmitter<CancelWork> for TitleBar {}

pub fn height(window: &Window) -> Pixels {
    if window.is_fullscreen() {
        px(0.0)
    } else {
        px(HEIGHT)
    }
}

impl Render for TitleBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if window.is_fullscreen() {
            return div().into_any_element();
        }
        let start = if cfg!(target_os = "macos") {
            TRAFFIC_LIGHTS_WIDTH
        } else {
            PADDING
        };
        div()
            .id("title-bar")
            .window_control_area(WindowControlArea::Drag)
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(HEIGHT))
            .pl(px(start))
            .bg(rgb(theme::BACKGROUND))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.pressed = event.click_count == 1;
                    cx.notify();
                    if event.click_count == 2 {
                        toggle_size(window);
                    }
                }),
            )
            .on_mouse_down(MouseButton::Right, |event, window, _| {
                if window.window_controls().window_menu {
                    window.show_window_menu(event.position);
                }
            })
            .child(logo::wordmark(WORDMARK_HEIGHT))
            .children(self.working.as_ref().map(|work| render_work(work, cx)))
            .children(self.pressed.then(|| follow_drag(cx)))
            .children(has_buttons(window).then(|| buttons(window, cx)))
            .into_any_element()
    }
}

fn render_work(work: &Work, cx: &mut Context<TitleBar>) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(GAP))
        .pl(px(PADDING))
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT_BRIGHT))
        .child(skeleton::spinner(cx).size(px(WORKING_SIZE)))
        .child(
            div()
                .truncate()
                .child(SharedString::from(work.label.clone())),
        )
        .when(work.elapsed_ms() >= SHOW_TIME_AFTER_MS, |this| {
            this.child(
                div()
                    .flex_none()
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(duration_label(Some(work.elapsed_ms()))),
            )
        })
        .when(work.can_cancel, |this| {
            this.child(
                div()
                    .id("cancel-work")
                    .occlude()
                    .underline()
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CancelWork)))
                    .child("Cancel"),
            )
        })
}

fn follow_drag(cx: &mut Context<TitleBar>) -> impl IntoElement + use<> {
    let (moved, released) = (cx.entity().downgrade(), cx.entity().downgrade());
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
                let pressed = moved.update(cx, |this, cx| this.release(cx));
                if pressed.unwrap_or_default() && event.dragging() {
                    window.start_window_move();
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                let _ = released.update(cx, |this, cx| this.release(cx));
            });
        },
    )
    .absolute()
    .size_0()
}

fn has_buttons(window: &Window) -> bool {
    if cfg!(target_os = "linux") {
        matches!(window.window_decorations(), Decorations::Client { .. })
    } else {
        cfg!(target_os = "windows")
    }
}

fn toggle_size(window: &Window) {
    if cfg!(target_os = "macos") {
        window.titlebar_double_click();
    } else if cfg!(target_os = "linux") && window.window_controls().maximize {
        window.zoom_window();
    }
}

fn buttons(window: &Window, cx: &mut Context<TitleBar>) -> Div {
    let controls = window.window_controls();
    let size_label = if window.is_maximized() {
        "Restore"
    } else {
        "Maximize"
    };
    div()
        .flex()
        .h_full()
        .when(controls.minimize, |this| {
            this.child(
                window_button("minimize-window", "Minimize", WindowControlArea::Min)
                    .when(cfg!(target_os = "linux"), |this| {
                        this.on_click(|_, window, _| window.minimize_window())
                    })
                    .child(div().w(px(SIGN_SIZE)).h_px().bg(rgb(theme::TEXT_SECONDARY))),
            )
        })
        .when(controls.maximize, |this| {
            this.child(
                window_button("maximize-window", size_label, WindowControlArea::Max)
                    .when(cfg!(target_os = "linux"), |this| {
                        this.on_click(|_, window, _| window.zoom_window())
                    })
                    .child(
                        div()
                            .size(px(SIGN_SIZE))
                            .border_1()
                            .border_color(rgb(theme::TEXT_SECONDARY)),
                    ),
            )
        })
        .child(
            window_button("close-window", "Close", WindowControlArea::Close)
                .when(cfg!(target_os = "linux"), |this| {
                    this.on_click(cx.listener(|_, _, _, cx| cx.emit(CloseWindow)))
                })
                .child(icons::CLOSE.size(CLOSE_SIZE)),
        )
}

fn window_button(id: &'static str, label: &'static str, area: WindowControlArea) -> Stateful<Div> {
    div()
        .id(id)
        .window_control_area(area)
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .w(px(BUTTON_WIDTH))
        .h_full()
        .text_color(rgb(theme::TEXT_SECONDARY))
        .hover(|style| style.bg(rgb(theme::SELECTED)))
        .tooltip(tooltip(label))
}

pub fn resize_edges(window: &Window) -> Vec<AnyElement> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return Vec::new();
    };
    if window.is_maximized() || window.is_fullscreen() {
        return Vec::new();
    }
    free_edges(tiling)
        .into_iter()
        .map(|edge| {
            let (edge_size, corner) = (px(EDGE), px(CORNER));
            let place = div().absolute();
            let (place, cursor) = match edge {
                ResizeEdge::Top => (
                    place.top_0().left_0().w_full().h(edge_size),
                    CursorStyle::ResizeUpDown,
                ),
                ResizeEdge::Bottom => (
                    place.bottom_0().left_0().w_full().h(edge_size),
                    CursorStyle::ResizeUpDown,
                ),
                ResizeEdge::Left => (
                    place.top_0().left_0().h_full().w(edge_size),
                    CursorStyle::ResizeLeftRight,
                ),
                ResizeEdge::Right => (
                    place.top_0().right_0().h_full().w(edge_size),
                    CursorStyle::ResizeLeftRight,
                ),
                ResizeEdge::TopLeft => (
                    place.top_0().left_0().size(corner),
                    CursorStyle::ResizeUpLeftDownRight,
                ),
                ResizeEdge::BottomRight => (
                    place.bottom_0().right_0().size(corner),
                    CursorStyle::ResizeUpLeftDownRight,
                ),
                ResizeEdge::TopRight => (
                    place.top_0().right_0().size(corner),
                    CursorStyle::ResizeUpRightDownLeft,
                ),
                ResizeEdge::BottomLeft => (
                    place.bottom_0().left_0().size(corner),
                    CursorStyle::ResizeUpRightDownLeft,
                ),
            };
            place
                .occlude()
                .cursor(cursor)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.start_window_resize(edge);
                })
                .into_any_element()
        })
        .collect()
}

fn free_edges(tiling: Tiling) -> Vec<ResizeEdge> {
    let (top, bottom) = (!tiling.top, !tiling.bottom);
    let (left, right) = (!tiling.left, !tiling.right);
    [
        (ResizeEdge::Top, top),
        (ResizeEdge::Bottom, bottom),
        (ResizeEdge::Left, left),
        (ResizeEdge::Right, right),
        (ResizeEdge::TopLeft, top && left),
        (ResizeEdge::TopRight, top && right),
        (ResizeEdge::BottomLeft, bottom && left),
        (ResizeEdge::BottomRight, bottom && right),
    ]
    .into_iter()
    .filter_map(|(edge, free)| free.then_some(edge))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_tiled_to_the_left_resizes_only_from_its_free_sides() {
        let tiling = Tiling {
            top: true,
            left: true,
            bottom: true,
            right: false,
        };
        assert_eq!(free_edges(tiling), [ResizeEdge::Right]);
        assert_eq!(free_edges(Tiling::default()).len(), 8);
    }
}
