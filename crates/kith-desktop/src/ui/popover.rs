use crate::zoom::px;
use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, rgb};

use crate::theme;

use super::radio;

const PADDING: f32 = 6.0;
const ROW_HEIGHT: f32 = 32.0;
const ROW_PADDING: f32 = 8.0;
const ROW_GAP: f32 = 8.0;
const RADIO_GAP: f32 = 10.0;

pub fn popover(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .flex()
        .flex_col()
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::POPOVER_LINE))
        .rounded(px(theme::PANEL_RADIUS))
        .text_size(px(theme::TEXT_SIZE))
        .text_color(rgb(theme::TEXT))
}

pub fn menu_rows() -> Div {
    div().flex().flex_col().p(px(PADDING))
}

pub fn menu_row(id: impl Into<ElementId>, selected: bool, color: u32) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(ROW_GAP))
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .text_color(rgb(color))
        .cursor_pointer()
        .when(selected, |this| {
            this.bg(rgb(theme::SELECTED)).text_color(rgb(bright(color)))
        })
        .hover(move |style| {
            style
                .bg(rgb(theme::SELECTED))
                .text_color(rgb(bright(color)))
        })
}

fn bright(color: u32) -> u32 {
    if color == theme::ERROR {
        color
    } else {
        theme::TEXT_BRIGHT
    }
}

pub fn radio_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    menu_row(id, false, theme::TEXT_SECONDARY)
        .gap(px(RADIO_GAP))
        .child(radio(selected))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

pub fn divider() -> Div {
    div()
        .flex_none()
        .h(px(1.0))
        .mx(px(4.0))
        .my(px(PADDING))
        .bg(rgb(theme::LINE))
}
