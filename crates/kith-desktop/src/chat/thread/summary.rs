use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, MouseButton, SharedString, div, prelude::*, rgb};
use jiff::tz::TimeZone;
use kith_core::{ThreadPreview, ThreadSummary};

use crate::{avatar::Avatar, chat::ChatView, icons, people, theme};

const MAX_WIDTH: f32 = 520.0;
const GAP: f32 = 8.0;
const PADDING_X: f32 = 8.0;
const PADDING_Y: f32 = 4.0;
const AVATAR_SIZE: f32 = 20.0;
const NAME_WIDTH: f32 = 160.0;

pub struct SummaryRow {
    label: SharedString,
    latest: Option<Latest>,
}

pub struct Latest {
    pub sender_id: Arc<str>,
    pub sender_name: SharedString,
    pub avatar: Avatar,
    pub color: u32,
    pub text: SharedString,
    pub time: SharedString,
}

impl SummaryRow {
    pub fn new(summary: ThreadSummary, zone: &TimeZone, time_format: &str) -> Self {
        Self {
            label: replies_label(summary.replies),
            latest: summary
                .latest
                .map(|latest| Latest::new(latest, zone, time_format)),
        }
    }
}

impl Latest {
    pub fn new(preview: ThreadPreview, zone: &TimeZone, time_format: &str) -> Self {
        Self {
            avatar: Avatar::new(&preview.sender_id, preview.sender_avatar),
            color: theme::sender_color(&preview.sender_id),
            sender_name: preview.sender_name.into(),
            sender_id: preview.sender_id,
            text: preview.text.into(),
            time: crate::chat::format_time(preview.timestamp_ms, time_format, zone),
        }
    }
}

pub fn replies_label(replies: u32) -> SharedString {
    match replies {
        1 => "1 reply".into(),
        count => format!("{count} replies").into(),
    }
}

pub fn render(
    view: &ChatView,
    summary: &SummaryRow,
    root_id: Arc<str>,
    index: usize,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    div()
        .id(("thread-summary", index))
        .mt(px(PADDING_Y))
        .max_w(px(MAX_WIDTH))
        .flex()
        .items_center()
        .gap(px(GAP))
        .px(px(PADDING_X))
        .py(px(PADDING_Y))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::SELECTED)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(
            cx.listener(move |this, _, window, cx| this.open_thread(root_id.clone(), window, cx)),
        )
        .child(
            div()
                .flex_none()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(icons::THREAD),
        )
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT))
                .child(summary.label.clone()),
        )
        .children(
            summary
                .latest
                .as_ref()
                .map(|latest| render_latest(view, latest, cx)),
        )
        .into_any_element()
}

pub fn render_latest(view: &ChatView, latest: &Latest, cx: &Context<ChatView>) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(GAP))
        .child(view.avatars.render(&latest.avatar, AVATAR_SIZE))
        .child(
            div()
                .min_w_0()
                .max_w(px(NAME_WIDTH))
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(latest.color))
                .child(people::name(&latest.sender_id, &latest.sender_name, cx)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(latest.text.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_color(rgb(theme::MUTED))
                .child(latest.time.clone()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_counts_read_naturally() {
        assert_eq!(replies_label(1).as_ref(), "1 reply");
        assert_eq!(replies_label(0).as_ref(), "0 replies");
        assert_eq!(replies_label(12).as_ref(), "12 replies");
    }
}
