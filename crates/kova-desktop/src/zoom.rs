use std::sync::atomic::{AtomicU16, Ordering};

use gpui::Pixels;

pub const DEFAULT: u16 = 100;
pub const MIN: u16 = 80;
pub const MAX: u16 = 150;
pub const STEP: u16 = 10;

static PERCENT: AtomicU16 = AtomicU16::new(DEFAULT);

pub fn percent() -> u16 {
    PERCENT.load(Ordering::Relaxed)
}

pub fn factor() -> f32 {
    f32::from(percent()) / 100.0
}

pub fn set(percent: u16) {
    PERCENT.store(clamp(percent), Ordering::Relaxed);
}

pub fn clamp(percent: u16) -> u16 {
    let stepped = percent.saturating_add(STEP / 2) / STEP * STEP;
    stepped.clamp(MIN, MAX)
}

pub fn px(value: f32) -> Pixels {
    gpui::px(value * factor())
}

pub fn unzoom(value: Pixels) -> f32 {
    f32::from(value) / factor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_stays_on_whole_steps_inside_its_range() {
        assert_eq!(clamp(104), 100);
        assert_eq!(clamp(126), 130);
        assert_eq!(clamp(900), MAX);
        assert_eq!(clamp(10), MIN);
        assert_eq!(clamp(u16::MAX), MAX);
    }
}
