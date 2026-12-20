use crate::zoom::px;
use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, Window, div, prelude::*, rgb};

use crate::{icons, theme};

use super::{section_label, tooltip};

pub const PAGE_WIDTH: f32 = 600.0;
const COMPACT_WINDOW: f32 = 640.0;
const COMPACT_PADDING: f32 = 20.0;
const NAV_WIDTH: f32 = 272.0;
const NAV_TOP: f32 = 20.0;
const NAV_INSET: f32 = 22.0;
const NAV_MARGIN: f32 = 12.0;
const NAV_ROW_HEIGHT: f32 = 32.0;
const NAV_ROW_PADDING: f32 = 10.0;
const GROUP_TOP: f32 = 18.0;
const GROUP_BOTTOM: f32 = 4.0;
const CONTENT_TOP: f32 = 56.0;
const CONTENT_LEFT: f32 = 64.0;
const DESCRIPTION_RIGHT: f32 = 88.0;
const CLOSE_TOP: f32 = 24.0;
const CLOSE_RIGHT: f32 = 28.0;
const CLOSE_SIZE: f32 = 32.0;
const CLOSE_ICON_SIZE: f32 = 18.0;
const CLOSE_GROUP: &str = "page-close";
const HINT_SIZE: f32 = 11.0;
const TITLE_GAP: f32 = 6.0;
const DESCRIPTION_GAP: f32 = 24.0;

pub fn is_compact(window: &Window) -> bool {
    window.viewport_size().width < px(COMPACT_WINDOW)
}

pub fn page_back(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GROUP_BOTTOM))
        .mb(px(NAV_MARGIN))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .child(icons::CHEVRON_LEFT)
        .child(label)
}

pub fn page_nav(id: impl Into<ElementId>, compact: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_none()
        .map(|this| {
            if compact {
                this.w_full()
            } else {
                this.w(px(NAV_WIDTH)).rounded_tr(px(theme::PANEL_RADIUS))
            }
        })
        .h_full()
        .pt(px(NAV_TOP))
        .overflow_y_scroll()
        .bg(rgb(theme::SURFACE))
}

pub fn nav_head(title: SharedString) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(NAV_ROW_PADDING))
        .px(px(NAV_INSET))
        .pb(px(TITLE_GAP))
        .text_size(px(theme::TITLE_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_BRIGHT))
        .child(div().min_w_0().truncate().child(title))
}

pub fn nav_group(label: &'static str) -> Div {
    section_label()
        .flex_none()
        .px(px(NAV_INSET))
        .pt(px(GROUP_TOP))
        .pb(px(GROUP_BOTTOM))
        .child(label)
}

pub fn nav_divider() -> Div {
    super::divider()
        .mx(px(NAV_INSET))
        .mt(px(NAV_MARGIN + GROUP_BOTTOM))
        .mb(px(NAV_MARGIN))
}

pub fn nav_row(id: &'static str, selected: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(px(NAV_ROW_HEIGHT))
        .mx(px(NAV_MARGIN))
        .px(px(NAV_ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .cursor_pointer()
        .text_color(rgb(if selected {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_SECONDARY
        }))
        .when(selected, |this| this.bg(rgb(theme::SELECTED)))
        .when(!selected, |this| {
            this.hover(|style| style.bg(rgb(theme::FIELD)))
        })
}

pub fn page_content(
    title: impl Into<SharedString>,
    description: impl IntoElement,
    back: Option<Stateful<Div>>,
) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .map(|this| {
            if back.is_some() {
                this.px(px(COMPACT_PADDING)).pt(px(COMPACT_PADDING))
            } else {
                this.pl(px(CONTENT_LEFT)).pt(px(CONTENT_TOP))
            }
        })
        .children(back)
        .child(
            div()
                .text_size(px(theme::PAGE_TITLE_TEXT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(title.into()),
        )
        .child(
            div()
                .pr(px(DESCRIPTION_RIGHT))
                .mt(px(TITLE_GAP))
                .mb(px(DESCRIPTION_GAP))
                .whitespace_normal()
                .text_color(rgb(theme::MUTED))
                .child(description),
        )
}

pub fn page_close(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .group(CLOSE_GROUP)
        .absolute()
        .top(px(CLOSE_TOP))
        .right(px(CLOSE_RIGHT))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(GROUP_BOTTOM))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .tooltip(tooltip("Close"))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(CLOSE_SIZE))
                .rounded_full()
                .bg(rgb(theme::FIELD))
                .group_hover(CLOSE_GROUP, |style| style.bg(rgb(theme::SELECTED)))
                .child(icons::CLOSE.size(CLOSE_ICON_SIZE)),
        )
        .child(
            div()
                .text_size(px(HINT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child("Esc"),
        )
}
