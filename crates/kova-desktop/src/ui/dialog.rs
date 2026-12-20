use crate::zoom::px;
use gpui::{AnyElement, Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, rgb};

use crate::theme;

const WIDTH: f32 = 480.0;
const PADDING: f32 = 20.0;
const HINT_GAP: f32 = 4.0;
const BODY_GAP: f32 = 16.0;

pub fn dialog_layer(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
}

pub fn dialog(
    title: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    body: AnyElement,
) -> Stateful<Div> {
    let hint = hint.into();
    div()
        .id("dialog")
        .flex()
        .flex_col()
        .w(px(WIDTH))
        .max_w_full()
        .max_h_full()
        .overflow_y_scroll()
        .p(px(PADDING))
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::POPOVER_LINE))
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex_none()
                .w_full()
                .whitespace_normal()
                .text_size(px(theme::TITLE_TEXT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(title.into()),
        )
        .when(!hint.is_empty(), |this| {
            this.child(
                div()
                    .flex_none()
                    .w_full()
                    .pt(px(HINT_GAP))
                    .whitespace_normal()
                    .text_size(px(theme::LABEL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child(hint),
            )
        })
        .child(div().flex_none().w_full().pt(px(BODY_GAP)).child(body))
}
