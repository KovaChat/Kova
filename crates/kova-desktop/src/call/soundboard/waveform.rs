use std::{cell::Cell, ops::RangeInclusive, rc::Rc};

use crate::zoom::{px, unzoom};
use gpui::{
    AnyElement, Bounds, Context, CursorStyle, FocusHandle, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Window, canvas, div, fill, point,
    prelude::*, relative, rgb, size,
};

use crate::theme;

use super::{
    SoundboardView,
    cut::{Cut, Grip},
};

const HEIGHT: f32 = 88.0;
const OVERVIEW_HEIGHT: f32 = 30.0;
const OVERVIEW_INSET: f32 = 5.0;
const BAR_WIDTH: f32 = 2.0;
const BAR_STEP: f32 = 4.0;
const SHORTEST_BAR: f32 = 2.0;
const INSET: f32 = 12.0;
const HANDLE_WIDTH: f32 = 4.0;
const REACH: f32 = 8.0;
const PLAYHEAD_WIDTH: f32 = 1.0;
const KEY_STEP_MS: u64 = 100;
const BIG_KEY_STEP_MS: u64 = 1000;

#[derive(Clone, Default)]
pub struct Area(Rc<Cell<(f32, f32)>>);

impl Area {
    fn fraction(&self, position: Pixels) -> f32 {
        let (start, width) = self.0.get();
        if width <= 0.0 {
            return 0.0;
        }
        ((f32::from(position) - start) / width).clamp(0.0, 1.0)
    }

    fn share(&self, pixels: f32) -> f32 {
        pixels / self.0.get().1.max(1.0)
    }
}

pub struct Waveform<'a> {
    pub peaks: &'a Rc<[f32]>,
    pub cut: Cut,
    pub area: &'a Area,
    pub grip: Option<Grip>,
    pub playhead: Option<f32>,
    pub handles: &'a [FocusHandle; 2],
}

pub fn render(waveform: Waveform, cx: &mut Context<SoundboardView>) -> AnyElement {
    let Waveform {
        peaks,
        cut,
        area,
        grip,
        playhead,
        handles,
    } = waveform;
    let (start, end) = (cut.fraction(cut.start_ms), cut.fraction(cut.end_ms));
    let shown = cut.peaks(peaks.len());
    let (peaks, measured) = (peaks.clone(), area.clone());
    let pressed = area.clone();
    let dragging = grip.map(|grip| (grip, area.clone(), cx.entity().downgrade()));
    div()
        .id("waveform")
        .relative()
        .w_full()
        .h(px(HEIGHT))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .cursor(CursorStyle::ResizeLeftRight)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let at = cut.at(pressed.fraction(event.position.x));
                let reach = cut.at(pressed.share(REACH)) - cut.window().0;
                this.grab(cut.grip(at, reach), at, cx);
            }),
        )
        .child(
            canvas(
                move |bounds: Bounds<Pixels>, _, _| {
                    let (x, width) = (f32::from(bounds.origin.x), f32::from(bounds.size.width));
                    measured.0.set((x, width));
                },
                move |bounds, _, window, _| {
                    paint_bars(bounds, &peaks[shown.clone()], INSET, start..=end, window);
                    let Some((grip, area, view)) = dragging.clone() else {
                        return;
                    };
                    let dropped = view.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                        let at = cut.at(area.fraction(event.position.x));
                        let _ = view.update(cx, |view, cx| view.drag(grip, at, cx));
                    });
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                        let _ = dropped.update(cx, |view, cx| view.drop_grip(cx));
                    });
                },
            )
            .absolute()
            .size_full(),
        )
        .children(playhead.map(|share| {
            let place = start + (end - start) * share;
            div()
                .absolute()
                .top_0()
                .left(relative(place))
                .w(px(PLAYHEAD_WIDTH))
                .h_full()
                .bg(rgb(theme::TEXT_BRIGHT))
        }))
        .child(handle(
            "cut-start",
            start,
            0.0,
            Grip::Start,
            &handles[0],
            cx,
        ))
        .child(handle(
            "cut-end",
            end,
            HANDLE_WIDTH,
            Grip::End,
            &handles[1],
            cx,
        ))
        .into_any_element()
}

fn paint_bars(
    bounds: Bounds<Pixels>,
    peaks: &[f32],
    inset: f32,
    bright: RangeInclusive<f32>,
    window: &mut Window,
) {
    let count = (unzoom(bounds.size.width) / BAR_STEP) as usize;
    let tallest = unzoom(bounds.size.height) - 2.0 * inset;
    let middle = bounds.origin.y + bounds.size.height / 2.0;
    for bar in 0..count {
        let from = bar * peaks.len() / count;
        let to = ((bar + 1) * peaks.len() / count).max(from + 1);
        let peak = peaks[from.min(peaks.len())..to.min(peaks.len())]
            .iter()
            .fold(0.0f32, |peak, next| peak.max(*next));
        let height = (peak * tallest).max(SHORTEST_BAR);
        let place = (bar as f32 + 0.5) / count as f32;
        let color = if bright.contains(&place) {
            theme::TEXT
        } else {
            theme::DIM
        };
        let x = bounds.origin.x + px(bar as f32 * BAR_STEP);
        let quad = Bounds::new(
            point(x, middle - px(height / 2.0)),
            size(px(BAR_WIDTH), px(height)),
        );
        window.paint_quad(fill(quad, rgb(color)));
    }
}

pub fn render_overview(
    peaks: &Rc<[f32]>,
    cut: Cut,
    area: &Area,
    moving: bool,
    cx: &mut Context<SoundboardView>,
) -> AnyElement {
    let (from, to) = cut.window();
    let bright = cut.share(from)..=cut.share(to);
    let (peaks, measured, pressed) = (peaks.clone(), area.clone(), area.clone());
    let moving = moving.then(|| (area.clone(), cx.entity().downgrade()));
    div()
        .id("sound-overview")
        .relative()
        .w_full()
        .h(px(OVERVIEW_HEIGHT))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.show_part(pressed.fraction(event.position.x), cx);
            }),
        )
        .child(
            canvas(
                move |bounds: Bounds<Pixels>, _, _| {
                    let (x, width) = (f32::from(bounds.origin.x), f32::from(bounds.size.width));
                    measured.0.set((x, width));
                },
                move |bounds, _, window, _| {
                    paint_bars(bounds, &peaks, OVERVIEW_INSET, bright.clone(), window);
                    let Some((area, view)) = moving.clone() else {
                        return;
                    };
                    let dropped = view.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                        let place = area.fraction(event.position.x);
                        let _ = view.update(cx, |view, cx| view.show_part(place, cx));
                    });
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                        let _ = dropped.update(cx, |view, cx| view.drop_grip(cx));
                    });
                },
            )
            .absolute()
            .size_full(),
        )
        .into_any_element()
}

fn handle(
    id: &'static str,
    place: f32,
    back: f32,
    grip: Grip,
    focus: &FocusHandle,
    cx: &mut Context<SoundboardView>,
) -> AnyElement {
    div()
        .id(id)
        .track_focus(focus)
        .tab_index(0)
        .absolute()
        .top_0()
        .left(relative(place))
        .ml(px(-back))
        .w(px(HANDLE_WIDTH))
        .h_full()
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::TEXT_SECONDARY))
        .focus(|style| style.bg(rgb(theme::TEXT_BRIGHT)))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
            let step = if event.keystroke.modifiers.shift {
                BIG_KEY_STEP_MS
            } else {
                KEY_STEP_MS
            };
            let later = match event.keystroke.key.as_str() {
                "left" => false,
                "right" => true,
                _ => return,
            };
            cx.stop_propagation();
            this.nudge(grip, step, later, cx);
        }))
        .into_any_element()
}
