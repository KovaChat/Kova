use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};

use crate::{
    motion, theme,
    ui::{dialog, dialog_layer},
};

use super::ChatView;

const GAP: f32 = 10.0;

pub fn render(
    title: impl Into<SharedString>,
    body: AnyElement,
    hint: SharedString,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let layer = dialog_layer("dialog-backdrop")
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_dialogs(cx);
        }))
        .child(dialog(title, hint, body));
    motion::appear(layer, "dialog-appears", cx)
}

pub enum Status {
    Idle,
    Working(SharedString),
    Failed(SharedString),
}

pub fn with_status(body: AnyElement, status: &Status) -> AnyElement {
    let line = match status {
        Status::Idle => None,
        Status::Working(text) => Some((text.clone(), theme::TEXT_SECONDARY)),
        Status::Failed(text) => Some((text.clone(), theme::ERROR)),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(body)
        .when_some(line, |this, (text, color)| {
            this.child(div().w_full().text_color(rgb(color)).child(text))
        })
        .into_any_element()
}
