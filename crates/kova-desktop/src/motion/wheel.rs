use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::zoom::px;
use gpui::{
    App, DispatchPhase, IsZero, KeyDownEvent, MouseDownEvent, Pixels, PlatformInput, ScrollDelta,
    ScrollEvent, ScrollSource, TouchPhase, Window, canvas, point, prelude::*,
};

use super::Glide;
use crate::settings::Settings;

const WHEEL_GLIDES: Duration = Duration::from_millis(140);
const WHOLE_LINE: f32 = 0.01;

#[derive(Clone)]
pub struct Wheel(Rc<RefCell<State>>);

struct State {
    x: Axis,
    y: Axis,
    gliding: bool,
    dispatching: bool,
}

struct Axis {
    glide: Glide,
    scrolled: f32,
}

impl Axis {
    fn resting() -> Self {
        Self {
            glide: Glide::resting(0.0),
            scrolled: 0.0,
        }
    }

    fn push(&mut self, distance: f32, cx: &App) {
        if distance != 0.0 {
            let target = next_target(self.scrolled, self.glide.target(), distance);
            self.glide = Glide::new(self.scrolled, target, WHEEL_GLIDES, cx);
        }
    }

    fn step(&mut self, scale: f32) -> f32 {
        let place = (self.glide.value() * scale).round() / scale;
        let step = place - self.scrolled;
        self.scrolled = place;
        step
    }
}

fn next_target(scrolled: f32, target: f32, distance: f32) -> f32 {
    let turns_around = (target - scrolled) * distance < 0.0;
    distance + if turns_around { scrolled } else { target }
}

fn is_notch(delta: &ScrollDelta) -> bool {
    let ScrollDelta::Lines(lines) = delta else {
        return false;
    };
    let whole = |lines: f32| (lines - lines.round()).abs() < WHOLE_LINE;
    !cfg!(target_os = "linux") || (whole(lines.x) && whole(lines.y))
}

impl Wheel {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(State {
            x: Axis::resting(),
            y: Axis::resting(),
            gliding: false,
            dispatching: false,
        })))
    }

    pub fn listen(&self) -> impl IntoElement + use<> {
        let wheel = self.clone();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let line_height = window.line_height();
                let (turning, pressing) = (wheel.clone(), wheel.clone());
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        turning.turned(event, line_height, window, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseDownEvent, _, _, _| pressing.stop());
                window.on_key_event(move |_: &KeyDownEvent, _, _, _| wheel.stop());
            },
        )
        .absolute()
    }

    fn stop(&self) {
        let mut state = self.0.borrow_mut();
        state.x = Axis::resting();
        state.y = Axis::resting();
    }

    fn turned(&self, event: &ScrollEvent, line_height: Pixels, window: &Window, cx: &mut App) {
        if self.0.borrow().dispatching {
            return;
        }
        if !is_notch(&event.delta)
            || !cx.global::<Settings>().smooth_scrolling
            || !super::enabled(cx)
        {
            self.stop();
            return;
        }
        cx.stop_propagation();
        let distance = event.delta.pixel_delta(line_height);
        let mut state = self.0.borrow_mut();
        state.x.push(distance.x.into(), cx);
        state.y.push(distance.y.into(), cx);
        if !state.gliding {
            state.gliding = true;
            drop(state);
            self.advance_on_next_frame(window);
        }
    }

    fn advance_on_next_frame(&self, window: &Window) {
        let wheel = self.clone();
        window.on_next_frame(move |window, cx| wheel.advance(window, cx));
    }

    fn advance(&self, window: &mut Window, cx: &mut App) {
        let scale = window.scale_factor();
        let step = {
            let mut state = self.0.borrow_mut();
            let moving = state.x.glide.is_moving() || state.y.glide.is_moving();
            let step = point(px(state.x.step(scale)), px(state.y.step(scale)));
            if !moving {
                state.x = Axis::resting();
                state.y = Axis::resting();
            }
            state.gliding = moving;
            state.dispatching = true;
            step
        };
        if !step.is_zero() {
            let scrolled = ScrollEvent {
                position: window.mouse_position(),
                delta: ScrollDelta::Pixels(step),
                modifiers: window.modifiers(),
                touch_phase: TouchPhase::Moved,
                source: ScrollSource::Pointer,
            };
            window.dispatch_event(PlatformInput::Scroll(scrolled), cx);
        }
        let mut state = self.0.borrow_mut();
        state.dispatching = false;
        if state.gliding {
            drop(state);
            self.advance_on_next_frame(window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notches_add_up_and_the_other_direction_turns_around_at_once() {
        assert_eq!(next_target(0.0, 0.0, -60.0), -60.0);
        assert_eq!(next_target(-20.0, -60.0, -60.0), -120.0);
        assert_eq!(next_target(-20.0, -120.0, 60.0), 40.0);
    }

    #[test]
    fn only_whole_notches_of_a_wheel_glide() {
        assert!(is_notch(&ScrollDelta::Lines(point(0.0, -3.0))));
        assert!(!is_notch(&ScrollDelta::Pixels(point(px(0.0), px(-3.0)))));
        if cfg!(target_os = "linux") {
            assert!(!is_notch(&ScrollDelta::Lines(point(0.0, 0.4))));
        }
    }
}
