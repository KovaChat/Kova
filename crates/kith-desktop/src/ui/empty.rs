use crate::zoom::px;
use gpui::{AnyElement, FontWeight, SharedString, div, prelude::*, rgb};

use crate::theme;

const GAP: f32 = 8.0;
const ICON_SIZE: f32 = 48.0;

pub fn big_icon(icon: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(ICON_SIZE))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .text_size(px(theme::TITLE_TEXT_SIZE * 1.5))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .child(icon)
        .into_any_element()
}

pub fn title(text: impl Into<SharedString>) -> AnyElement {
    div()
        .mt(px(GAP))
        .w_full()
        .whitespace_normal()
        .text_size(px(theme::TITLE_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_BRIGHT))
        .child(text.into())
        .into_any_element()
}

pub fn text(text: &'static str) -> AnyElement {
    div()
        .w_full()
        .whitespace_normal()
        .text_color(rgb(theme::MUTED))
        .child(text)
        .into_any_element()
}
