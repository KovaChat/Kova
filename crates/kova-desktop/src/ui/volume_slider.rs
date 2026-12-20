use std::rc::Rc;

use gpui::{
    App, Div, ElementId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Stateful,
    canvas, prelude::*,
};
use kova_core::MAX_VOLUME;

use super::slider::{SliderTrack, slider};

pub fn volume_slider(
    id: impl Into<ElementId>,
    volume: u32,
    track: &SliderTrack,
    change: impl Fn(u32, &mut App) + 'static,
    settled: impl Fn(&mut App) + 'static,
) -> Stateful<Div> {
    let most = MAX_VOLUME as f32;
    let change = move |fraction: f32, cx: &mut App| change((fraction * most).round() as u32, cx);
    drag_slider(id, volume as f32 / most, track, change, settled)
}

pub fn drag_slider(
    id: impl Into<ElementId>,
    fraction: f32,
    track: &SliderTrack,
    change: impl Fn(f32, &mut App) + 'static,
    settled: impl Fn(&mut App) + 'static,
) -> Stateful<Div> {
    let change = Rc::new(change);
    let settled = Rc::new(settled);
    let (pressed, dragged) = (track.clone(), track.clone());
    let press = change.clone();
    slider(id, fraction, track)
        .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            pressed.set_dragging(true);
            press(pressed.fraction(event.position.x), cx);
        })
        .child(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    if !dragged.is_dragging() {
                        return;
                    }
                    let track = dragged.clone();
                    let change = change.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                        if track.is_dragging() {
                            change(track.fraction(event.position.x), cx);
                        }
                    });
                    let track = dragged.clone();
                    let settled = settled.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                        if track.is_dragging() {
                            track.set_dragging(false);
                            settled(cx);
                        }
                    });
                },
            )
            .absolute(),
        )
}
