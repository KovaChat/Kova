mod autoscroll;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(target_os = "windows")]
mod registry;
mod wheel;

use kova_platform::clock::Instant;
use std::time::Duration;

use crate::zoom::px;
use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, ElementId, Global, Pixels, point, prelude::*,
    size,
};

use crate::settings::Settings;

pub use autoscroll::Autoscroll;
pub use wheel::Wheel;

pub const PICTURE_OPENS: Duration = Duration::from_millis(220);
pub const PICTURE_CLOSES: Duration = Duration::from_millis(180);
pub const MESSAGE_SENT: Duration = Duration::from_millis(160);
pub const BAR_MOVES: Duration = Duration::from_millis(130);
pub const CHAT_ARRIVES: Duration = Duration::from_millis(200);
pub const ARRIVAL_DISTANCE: f32 = 70.0;
pub const MARK_STAYS: Duration = Duration::from_millis(800);
pub const MARK_FADES: Duration = Duration::from_millis(600);
pub const TILES_MOVE: Duration = Duration::from_millis(200);
pub const ROWS_SORT: Duration = Duration::from_millis(140);
pub const PANEL_SLIDES: Duration = Duration::from_millis(320);
const LAYER_APPEARS: Duration = Duration::from_millis(130);

const EASE_X: (f32, f32) = (0.2, 0.25);
const EASE_Y: (f32, f32) = (0.9, 1.0);
const EASE_STEPS: usize = 12;

struct SystemMotion {
    reduced: bool,
}

impl Global for SystemMotion {}

#[cfg(target_os = "linux")]
pub fn start(cx: &mut App) {
    cx.set_global(SystemMotion { reduced: false });
    cx.spawn(async move |cx| {
        let follow =
            portal::follow(|reduced| cx.update(|cx| cx.set_global(SystemMotion { reduced })));
        if let Err(error) = follow.await {
            log::info!("the desktop does not say if it wants less motion: {error}");
        }
    })
    .detach();
}

#[cfg(target_os = "windows")]
pub fn start(cx: &mut App) {
    cx.set_global(SystemMotion {
        reduced: registry::wants_less(),
    });
}

#[cfg(target_family = "wasm")]
pub fn start(cx: &mut App) {
    cx.set_global(SystemMotion { reduced: false });
    let app = cx.to_async();
    kova_platform::page::watch_reduced_motion(move |reduced| {
        app.spawn(async move |cx| cx.update(|cx| cx.set_global(SystemMotion { reduced })))
            .detach();
    });
}

#[cfg(target_os = "macos")]
pub fn start(cx: &mut App) {
    cx.set_global(SystemMotion { reduced: false });
}

pub fn enabled(cx: &App) -> bool {
    cx.global::<Settings>().animations && !cx.global::<SystemMotion>().reduced
}

pub fn appear(
    element: impl IntoElement + Styled + 'static,
    id: impl Into<ElementId>,
    cx: &App,
) -> AnyElement {
    if !enabled(cx) {
        return element.into_any_element();
    }
    element
        .with_animation(
            id,
            Animation::new(LAYER_APPEARS).with_easing(ease),
            |element, shown| element.opacity(shown),
        )
        .into_any_element()
}

#[derive(Clone, Copy, Debug)]
pub struct Glide {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Glide {
    pub fn resting(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            duration: Duration::ZERO,
        }
    }

    pub fn new(from: f32, to: f32, duration: Duration, cx: &App) -> Self {
        Self {
            from,
            to,
            start: Instant::now(),
            duration: if enabled(cx) {
                duration
            } else {
                Duration::ZERO
            },
        }
    }

    pub fn after(self, delay: Duration) -> Self {
        if self.duration.is_zero() {
            return self;
        }
        Self {
            start: self.start + delay,
            ..self
        }
    }

    pub fn aim(&mut self, to: f32, duration: Duration, cx: &App) {
        if self.to != to {
            *self = Self::new(self.value(), to, duration, cx);
        }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn value(&self) -> f32 {
        self.value_after(self.start.elapsed())
    }

    pub fn is_moving(&self) -> bool {
        self.from != self.to && Instant::now() < self.start + self.duration
    }

    fn value_after(&self, elapsed: Duration) -> f32 {
        if elapsed >= self.duration {
            return self.to;
        }
        let progress = ease(elapsed.as_secs_f32() / self.duration.as_secs_f32());
        mix(self.from, self.to, progress)
    }
}

fn mix(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

pub fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, progress: f32) -> Bounds<Pixels> {
    let mix = |from: Pixels, to: Pixels| px(mix(from.into(), to.into(), progress));
    Bounds {
        origin: point(
            mix(from.origin.x, to.origin.x),
            mix(from.origin.y, to.origin.y),
        ),
        size: size(
            mix(from.size.width, to.size.width),
            mix(from.size.height, to.size.height),
        ),
    }
}

fn ease(progress: f32) -> f32 {
    let curve = |(first, second): (f32, f32), t: f32| {
        let rest = 1.0 - t;
        3.0 * rest * rest * t * first + 3.0 * rest * t * t * second + t * t * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..EASE_STEPS {
        let middle = (low + high) / 2.0;
        if curve(EASE_X, middle) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(EASE_Y, (low + high) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glide(from: f32, to: f32) -> Glide {
        Glide {
            from,
            to,
            start: Instant::now(),
            duration: BAR_MOVES,
        }
    }

    #[test]
    fn a_glide_starts_fast_and_ends_exactly_at_its_target() {
        let glide = glide(10.0, 110.0);
        assert!((glide.value_after(Duration::ZERO) - 10.0).abs() < 0.2);
        assert!(glide.value_after(BAR_MOVES / 4) > 70.0);
        assert_eq!(glide.value_after(BAR_MOVES), 110.0);
        assert_eq!(glide.value_after(BAR_MOVES * 9), 110.0);
        let mut previous = 10.0;
        for step in 1..=100 {
            let value = glide.value_after(BAR_MOVES * step / 100);
            assert!(value >= previous - 0.1 && value <= 110.1, "{step}: {value}");
            previous = value;
        }
    }

    #[test]
    fn a_resting_or_instant_glide_never_moves() {
        assert!(!Glide::resting(5.0).is_moving());
        let instant = Glide {
            duration: Duration::ZERO,
            ..glide(0.0, 5.0)
        };
        assert!(!instant.is_moving());
        assert_eq!(instant.after(BAR_MOVES).value(), 5.0);
    }
}
