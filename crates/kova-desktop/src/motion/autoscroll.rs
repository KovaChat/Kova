use kova_platform::clock::Instant;
use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::zoom::{px, unzoom};
use gpui::{
    App, DispatchPhase, HitboxBehavior, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase,
    Window, canvas, point, prelude::*,
};

const REST: f32 = 12.0;
const SPEED: f32 = 6.0;
const GAIN: f32 = 0.04;
const LONGEST_STEP: Duration = Duration::from_millis(50);

struct Held {
    anchor: Point<Pixels>,
    pointer: Point<Pixels>,
    left_over: f32,
    moving_since: Option<Instant>,
}

#[derive(Clone, Default)]
pub struct Autoscroll(Rc<RefCell<Option<Held>>>);

fn speed(distance: f32) -> f32 {
    let beyond = (distance.abs() - REST).max(0.0);
    (beyond * SPEED + beyond * beyond * GAIN).copysign(distance)
}

impl Held {
    fn speed(&self) -> f32 {
        speed(unzoom(self.pointer.y - self.anchor.y))
    }
}

impl Autoscroll {
    pub fn anchor(&self) -> Option<Point<Pixels>> {
        self.0.borrow().as_ref().map(|held| held.anchor)
    }

    pub fn listen(&self) -> impl IntoElement + use<> {
        let scroll = self.clone();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                let (pressed, moved, released) = (scroll.clone(), scroll.clone(), scroll.clone());
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let starts = event.button == MouseButton::Middle && hitbox.is_hovered(window);
                    if pressed.stop(window) {
                        cx.stop_propagation();
                    } else if starts {
                        pressed.start(event.position, window);
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
                    moved.follow(event.position, window);
                });
                window.on_mouse_event(move |event: &MouseUpEvent, _, window, _| {
                    if event.button == MouseButton::Middle && released.is_away() {
                        released.stop(window);
                    }
                });
                window.on_key_event(move |_: &KeyDownEvent, _, window, _| {
                    scroll.stop(window);
                });
            },
        )
        .absolute()
        .size_full()
    }

    fn start(&self, anchor: Point<Pixels>, window: &mut Window) {
        *self.0.borrow_mut() = Some(Held {
            anchor,
            pointer: anchor,
            left_over: 0.0,
            moving_since: None,
        });
        window.refresh();
    }

    fn stop(&self, window: &mut Window) -> bool {
        let stopped = self.0.borrow_mut().take().is_some();
        if stopped {
            window.refresh();
        }
        stopped
    }

    fn is_away(&self) -> bool {
        self.0
            .borrow()
            .as_ref()
            .is_some_and(|held| held.speed() != 0.0)
    }

    fn follow(&self, pointer: Point<Pixels>, window: &Window) {
        let mut state = self.0.borrow_mut();
        let Some(held) = state.as_mut() else {
            return;
        };
        held.pointer = pointer;
        if held.speed() != 0.0 && held.moving_since.is_none() {
            held.moving_since = Some(Instant::now());
            drop(state);
            self.advance_on_next_frame(window);
        }
    }

    fn advance_on_next_frame(&self, window: &Window) {
        let scroll = self.clone();
        window.on_next_frame(move |window, cx| scroll.advance(window, cx));
    }

    fn advance(&self, window: &mut Window, cx: &mut App) {
        if !window.is_window_active() {
            self.stop(window);
            return;
        }
        let scale = window.scale_factor();
        let (anchor, step) = {
            let mut state = self.0.borrow_mut();
            let Some(held) = state.as_mut() else {
                return;
            };
            let Some(since) = held.moving_since.take() else {
                return;
            };
            let speed = held.speed();
            if speed == 0.0 {
                held.left_over = 0.0;
                return;
            }
            held.moving_since = Some(Instant::now());
            let wanted = held.left_over + speed * since.elapsed().min(LONGEST_STEP).as_secs_f32();
            let step = (wanted * scale).trunc() / scale;
            held.left_over = wanted - step;
            (held.anchor, step)
        };
        if step != 0.0 {
            let scrolled = ScrollEvent {
                position: anchor,
                delta: ScrollDelta::Pixels(point(px(0.0), px(-step))),
                modifiers: window.modifiers(),
                touch_phase: TouchPhase::Moved,
                source: ScrollSource::Pointer,
            };
            window.dispatch_event(PlatformInput::Scroll(scrolled), cx);
        }
        self.advance_on_next_frame(window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_rests_near_the_start_and_speeds_up_with_the_distance() {
        assert_eq!(speed(REST), 0.0);
        assert_eq!(speed(-REST), 0.0);
        assert!(speed(60.0) > 0.0 && speed(-60.0) < 0.0);
        assert!(speed(200.0) > 2.0 * speed(100.0));
    }
}
