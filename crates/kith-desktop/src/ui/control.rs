use crate::zoom::px;
use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, rgb};

use crate::{icons, theme};

const RADIO_SIZE: f32 = 16.0;
const RADIO_DOT_SIZE: f32 = 8.0;
const CHECK_SIZE: f32 = 14.0;
const SWITCH_WIDTH: f32 = 34.0;
const SWITCH_HEIGHT: f32 = 18.0;
const CHOICE_HEIGHT: f32 = 30.0;
const CHOICE_PADDING: f32 = 10.0;
const KNOB_INSET: f32 = 2.0;
const TAB_PADDING: f32 = 8.0;
const TAB_LINE: f32 = 2.0;

pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let knob = SWITCH_HEIGHT - 2.0 * KNOB_INSET;
    div()
        .id(id)
        .relative()
        .flex_none()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .rounded(px(theme::RADIUS))
        .bg(rgb(if on { theme::ACCENT } else { theme::SELECTED }))
        .cursor_pointer()
        .child(
            div()
                .absolute()
                .top(px(KNOB_INSET))
                .left(px(if on {
                    SWITCH_WIDTH - knob - KNOB_INSET
                } else {
                    KNOB_INSET
                }))
                .size(px(knob))
                .rounded_full()
                .bg(rgb(if on { theme::ON_ACCENT } else { theme::MUTED })),
        )
}

pub fn radio(selected: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(RADIO_SIZE))
        .rounded_full()
        .border(px(1.5))
        .border_color(rgb(if selected { theme::ACCENT } else { theme::DIM }))
        .when(selected, |this| {
            this.child(
                div()
                    .size(px(RADIO_DOT_SIZE))
                    .rounded_full()
                    .bg(rgb(theme::ACCENT)),
            )
        })
}

pub fn check_box(checked: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(RADIO_SIZE))
        .rounded(px(theme::SMALL_RADIUS))
        .bg(rgb(if checked {
            theme::ACCENT
        } else {
            theme::SELECTED
        }))
        .text_color(rgb(theme::ON_ACCENT))
        .when(checked, |this| this.child(icons::CHECK.size(CHECK_SIZE)))
}

pub fn choice(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(CHOICE_HEIGHT))
        .px(px(CHOICE_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(if selected {
            theme::SELECTED
        } else {
            theme::FIELD
        }))
        .text_color(rgb(if selected {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_SECONDARY
        }))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .child(label.into())
}

pub fn section_label() -> Div {
    div()
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_SECONDARY))
}

pub fn tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h_full()
        .px(px(TAB_PADDING))
        .text_color(rgb(if selected {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_SECONDARY
        }))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .focus_visible(|style| style.text_color(rgb(theme::TEXT_BRIGHT)).underline())
        .child(label.into())
        .when(selected, |this| {
            this.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(TAB_LINE))
                    .bg(rgb(theme::ACCENT)),
            )
        })
}
