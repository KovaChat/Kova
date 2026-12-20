#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod menu;
#[cfg(not(target_os = "linux"))]
mod native;

#[cfg(target_os = "linux")]
pub use linux::Tray;
#[cfg(not(target_os = "linux"))]
pub use native::Tray;

const OPEN_LABEL: &str = "Open Kova";
const EXIT_LABEL: &str = "Exit Kova";

use crate::theme;

const ICON_SIZE: i32 = 32;
const SAMPLES: i32 = 4;
const UNITS_PER_PIXEL: f32 = 2.0;
const MARK_ORIGIN_X: f32 = 17.0;
const MARK_ORIGIN_Y: f32 = 16.0;
const STEM_LEFT: f32 = 19.0;
const STEM_RIGHT: f32 = 33.0;
const MARK_TOP: f32 = 18.0;
const MARK_BOTTOM: f32 = 78.0;
const MARK_MIDDLE: f32 = 48.0;
const CHEVRON_TIP: f32 = 39.0;
const CHEVRON_WIDTH: f32 = 17.0;
const CHEVRON_FLAT: f32 = 5.0;
const CHEVRON_REACH: f32 = 30.0;
const CHEVRON_SLOPE: f32 = 21.0 / 25.0;
const DOT_SIZE: i32 = 8;
const DOT_GAP: i32 = 1;
const OPAQUE: u8 = 0xff;
const CLEAR: [u8; 4] = [0; 4];

fn icon(attention: bool) -> Vec<u8> {
    let mut data = Vec::with_capacity((ICON_SIZE * ICON_SIZE * 4) as usize);
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            data.extend_from_slice(&pixel(x, y, attention));
        }
    }
    data
}

fn pixel(x: i32, y: i32, attention: bool) -> [u8; 4] {
    if attention {
        let dot_left = ICON_SIZE - DOT_SIZE;
        if x >= dot_left && y < DOT_SIZE {
            return argb(OPAQUE, theme::TEXT_BRIGHT);
        }
        if x >= dot_left - DOT_GAP && y < DOT_SIZE + DOT_GAP {
            return CLEAR;
        }
    }
    let mut hits = 0;
    let mut color = theme::TEXT;
    for sample_y in 0..SAMPLES {
        for sample_x in 0..SAMPLES {
            let offset = |pixel: i32, sample: i32| {
                (pixel as f32 + (sample as f32 + 0.5) / SAMPLES as f32) * UNITS_PER_PIXEL
            };
            if let Some(found) = mark_color(
                MARK_ORIGIN_X + offset(x, sample_x),
                MARK_ORIGIN_Y + offset(y, sample_y),
            ) {
                hits += 1;
                color = found;
            }
        }
    }
    match hits {
        0 => CLEAR,
        hits => argb(
            (hits * i32::from(OPAQUE) / (SAMPLES * SAMPLES)) as u8,
            color,
        ),
    }
}

fn mark_color(x: f32, y: f32) -> Option<u32> {
    if !(MARK_TOP..=MARK_BOTTOM).contains(&y) {
        return None;
    }
    if (STEM_LEFT..=STEM_RIGHT).contains(&x) {
        return Some(theme::TEXT);
    }
    let distance = (y - MARK_MIDDLE).abs();
    let left = CHEVRON_TIP + (distance - CHEVRON_FLAT).max(0.0) * CHEVRON_SLOPE;
    (distance <= CHEVRON_REACH && (left..=left + CHEVRON_WIDTH).contains(&x))
        .then_some(theme::ACCENT)
}

fn argb(alpha: u8, color: u32) -> [u8; 4] {
    [alpha, (color >> 16) as u8, (color >> 8) as u8, color as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_icon_draws_the_mark_and_a_bright_corner_for_attention() {
        assert_eq!(pixel(4, 16, false), argb(OPAQUE, theme::TEXT));
        assert_eq!(pixel(13, 16, false), argb(OPAQUE, theme::ACCENT));
        assert_eq!(pixel(0, 0, false), CLEAR);
        assert_eq!(pixel(10, 16, false), CLEAR);
        assert_eq!(
            pixel(ICON_SIZE - 1, 0, true),
            argb(OPAQUE, theme::TEXT_BRIGHT)
        );
        assert_eq!(pixel(ICON_SIZE - DOT_SIZE - 1, 2, true), CLEAR);
        assert_eq!(icon(false).len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
    }
}
