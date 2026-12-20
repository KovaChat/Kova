use std::time::Duration;

use crate::zoom::px;
use gpui::{AnyElement, App, Context, Global, SharedString, div, prelude::*, rgb};

use crate::{icons, theme};

const LIFETIME: Duration = Duration::from_secs(6);
const MAX_VISIBLE: usize = 3;
const MARGIN: f32 = 16.0;
const TOP_OFFSET: f32 = 56.0;
const GAP: f32 = 8.0;
const PADDING: f32 = 12.0;
const WIDTH: f32 = 380.0;

struct Toast {
    id: u64,
    message: SharedString,
    error: bool,
}

#[derive(Default)]
struct Reports(Vec<(SharedString, bool)>);

impl Global for Reports {}

pub fn report(message: impl Into<SharedString>, cx: &mut App) {
    let message = message.into();
    cx.default_global::<Reports>().0.push((message, true));
}

pub fn tell(message: impl Into<SharedString>, cx: &mut App) {
    let message = message.into();
    cx.default_global::<Reports>().0.push((message, false));
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next_id: u64,
}

pub trait HasToasts: 'static {
    fn toasts(&mut self) -> &mut Toasts;
}

impl Toasts {
    pub fn show_reports<T: HasToasts>(cx: &mut Context<T>) {
        cx.default_global::<Reports>();
        cx.observe_global::<Reports>(|this, cx| {
            if cx.global::<Reports>().0.is_empty() {
                return;
            }
            for (message, error) in std::mem::take(&mut cx.global_mut::<Reports>().0) {
                this.toasts().push(message, error, cx);
            }
        })
        .detach();
        cx.global_mut::<Reports>();
    }

    pub fn error<T: HasToasts>(&mut self, message: impl Into<SharedString>, cx: &mut Context<T>) {
        self.push(message.into(), true, cx);
    }

    pub fn info<T: HasToasts>(&mut self, message: impl Into<SharedString>, cx: &mut Context<T>) {
        self.push(message.into(), false, cx);
    }

    fn push<T: HasToasts>(&mut self, message: SharedString, error: bool, cx: &mut Context<T>) {
        let message = readable(message);
        self.items.retain(|toast| toast.message != message);
        if self.items.len() == MAX_VISIBLE {
            self.items.remove(0);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Toast { id, message, error });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LIFETIME).await;
            let _ = this.update(cx, |this, cx| {
                this.toasts().dismiss(id);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn dismiss(&mut self, id: u64) {
        self.items.retain(|toast| toast.id != id);
    }

    pub fn render<T: HasToasts>(&self, cx: &mut Context<T>) -> Option<AnyElement> {
        if self.items.is_empty() {
            return None;
        }
        Some(
            div()
                .id("toasts")
                .occlude()
                .absolute()
                .right(px(MARGIN))
                .top(px(TOP_OFFSET))
                .flex()
                .flex_col()
                .gap(px(GAP))
                .w(px(WIDTH))
                .children(self.items.iter().map(|toast| {
                    let id = toast.id;
                    div()
                        .id(("toast", id))
                        .flex()
                        .items_start()
                        .gap(px(GAP))
                        .p(px(PADDING))
                        .bg(rgb(theme::SURFACE))
                        .border_1()
                        .border_color(rgb(theme::POPOVER_LINE))
                        .rounded(px(theme::PANEL_RADIUS))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(theme::FIELD)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toasts().dismiss(id);
                            cx.notify();
                        }))
                        .child(if toast.error {
                            div().text_color(rgb(theme::ERROR)).child(icons::ALERT)
                        } else {
                            div()
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .child(icons::CHECK)
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .whitespace_normal()
                                .text_color(rgb(theme::TEXT))
                                .child(toast.message.clone()),
                        )
                        .child(div().text_color(rgb(theme::MUTED)).child(icons::CLOSE))
                }))
                .into_any_element(),
        )
    }
}

fn readable(message: SharedString) -> SharedString {
    let mut chars = message.trim().chars();
    let Some(first) = chars.next() else {
        return message;
    };
    let mut text: String = first.to_uppercase().chain(chars).collect();
    if !text.ends_with(['.', '?', '!']) {
        text.push('.');
    }
    text.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_errors_become_sentences() {
        assert_eq!(
            readable("failed to join the call: no LiveKit server".into()),
            "Failed to join the call: no LiveKit server."
        );
        assert_eq!(readable("Done.".into()), "Done.");
    }
}
