use crate::zoom::px;
use gpui::{Bounds, Div, canvas, div, fill, point, prelude::*, rgb, size};
use kova_core::QrImage;

use crate::theme;

const MODULE: f32 = 4.0;
const QUIET_MODULES: usize = 4;

pub fn code(image: &QrImage) -> Div {
    let side = px((image.width + 2 * QUIET_MODULES) as f32 * MODULE);
    let bars = bars(image);
    div()
        .flex_none()
        .size(side)
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::TEXT))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    for (row, start, length) in bars {
                        let corner = point(
                            px((start + QUIET_MODULES) as f32 * MODULE),
                            px((row + QUIET_MODULES) as f32 * MODULE),
                        );
                        let bar = Bounds::new(
                            bounds.origin + corner,
                            size(px(length as f32 * MODULE), px(MODULE)),
                        );
                        window.paint_quad(fill(bar, rgb(theme::BACKGROUND)));
                    }
                },
            )
            .size_full(),
        )
}

fn bars(image: &QrImage) -> Vec<(usize, usize, usize)> {
    let mut bars = Vec::new();
    for (row, modules) in image.dark.chunks(image.width).enumerate() {
        let mut column = 0;
        for run in modules.chunk_by(|left, right| left == right) {
            if run[0] {
                bars.push((row, column, run.len()));
            }
            column += run.len();
        }
    }
    bars
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_modules_join_into_bars_per_row() {
        let image = QrImage {
            width: 3,
            dark: [true, true, false, false, false, true].into(),
        };
        assert_eq!(bars(&image), [(0, 0, 2), (1, 2, 1)]);
    }
}
