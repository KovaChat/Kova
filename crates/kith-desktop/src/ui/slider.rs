use std::{cell::Cell, rc::Rc};

use crate::zoom::px;
use gpui::{Div, ElementId, Pixels, Stateful, canvas, div, prelude::*, relative, rgb};

use crate::theme;

const HIT_HEIGHT: f32 = 14.0;
const TRACK_HEIGHT: f32 = 4.0;
const KNOB_WIDTH: f32 = 6.0;

#[derive(Clone, Default)]
pub struct SliderTrack {
    bounds: Rc<Cell<(f32, f32)>>,
    dragging: Rc<Cell<bool>>,
}

impl SliderTrack {
    pub fn fraction(&self, position: Pixels) -> f32 {
        let (start, width) = self.bounds.get();
        if width <= 0.0 {
            return 0.0;
        }
        ((f32::from(position) - start) / width).clamp(0.0, 1.0)
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging.get()
    }

    pub(super) fn set_dragging(&self, dragging: bool) {
        self.dragging.set(dragging);
    }
}

pub fn slider(id: impl Into<ElementId>, fraction: f32, track: &SliderTrack) -> Stateful<Div> {
    let bounds = track.bounds.clone();
    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .w_full()
        .h(px(HIT_HEIGHT))
        .cursor_pointer()
        .child(
            canvas(
                move |area, _, _| {
                    bounds.set((f32::from(area.origin.x), f32::from(area.size.width)))
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .w_full()
                .h(px(TRACK_HEIGHT))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::SELECTED))
                .child(
                    div()
                        .w(relative(fraction))
                        .h_full()
                        .rounded(px(theme::RADIUS))
                        .bg(rgb(theme::TEXT_SECONDARY)),
                ),
        )
        .child(
            div()
                .absolute()
                .left(relative(fraction))
                .top_0()
                .ml(px(-KNOB_WIDTH / 2.0))
                .w(px(KNOB_WIDTH))
                .h(px(HIT_HEIGHT))
                .rounded_full()
                .bg(rgb(theme::TEXT_BRIGHT)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_map_to_fractions_of_the_track() {
        let track = SliderTrack::default();
        assert_eq!(track.fraction(px(50.0)), 0.0);
        track.bounds.set((100.0, 200.0));
        assert_eq!(track.fraction(px(50.0)), 0.0);
        assert_eq!(track.fraction(px(150.0)), 0.25);
        assert_eq!(track.fraction(px(900.0)), 1.0);
    }
}
