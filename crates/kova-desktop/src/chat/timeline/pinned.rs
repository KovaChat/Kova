use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, rgb};
use kova_core::{
    Applied, ListChange, ListFollower, ListKind, MessageId, TimelineItem, without_small_marks,
};

use crate::{chat::ChatView, icons, people, settings::Settings, theme, ui::icon_button};

use super::{Content, MessageRow, Row, format_time};

const PADDING: f32 = 16.0;
const LIST_PADDING: f32 = 6.0;
const GAP: f32 = 4.0;
const DATE_FORMAT: &str = "%-d %b %Y";
const CODE_FENCE: &str = "```";

#[derive(Default)]
pub struct Pins {
    event_ids: Vec<Arc<str>>,
    panel: Option<Vec<Entry>>,
    follow: ListFollower,
}

struct Entry {
    row: Row,
    text: SharedString,
    date: SharedString,
}

impl Pins {
    pub fn count(&self) -> usize {
        self.event_ids.len()
    }

    pub fn is_open(&self) -> bool {
        self.panel.is_some()
    }
}

impl ChatView {
    pub fn pins_changed(&mut self, room_id: &str, event_ids: Vec<Arc<str>>) {
        if self.is_open(room_id) {
            self.pins.event_ids = event_ids;
        }
    }

    pub fn pin_action(&self, id: &MessageId) -> Option<bool> {
        let event_id = id.event_id()?;
        self.may_here(|rights| rights.pin).then(|| {
            !self
                .pins
                .event_ids
                .iter()
                .any(|pinned| &**pinned == event_id)
        })
    }

    pub fn pinned_timeline(
        &mut self,
        room_id: &str,
        changes: Vec<ListChange<TimelineItem>>,
        cx: &mut Context<Self>,
    ) {
        if !self.is_open(room_id) {
            return;
        }
        let Some(entries) = &mut self.pins.panel else {
            return;
        };
        let clock_24h = cx.global::<Settings>().clock_24h;
        let nicknames = crate::people::map(cx);
        for change in changes {
            let change = change.map(|item| {
                let row = Row::new(item, &self.zone, clock_24h, &nicknames);
                let (text, date) = match &row {
                    Row::Message(message) => (
                        preview(message),
                        format_time(message.timestamp_ms, DATE_FORMAT, &self.zone),
                    ),
                    _ => Default::default(),
                };
                Entry { row, text, date }
            });
            if self.pins.follow.apply(change, entries) == Applied::Broken {
                self.client.list_broken(ListKind::Pins);
            }
        }
        cx.notify();
    }

    pub fn open_pins(&mut self) {
        self.pins.panel = Some(Vec::new());
        self.pins.follow.restart();
        self.client.show_pins(true);
    }

    pub fn close_pins(&mut self) -> bool {
        let open = self.pins.panel.take().is_some();
        if open {
            self.client.show_pins(false);
        }
        open
    }

    pub fn reset_pins(&mut self) {
        self.close_pins();
        self.pins = Pins::default();
    }

    pub fn render_pins(&self, cx: &mut Context<Self>) -> AnyElement {
        let messages: Vec<AnyElement> = self
            .pins
            .panel
            .iter()
            .flatten()
            .rev()
            .enumerate()
            .filter_map(|(index, entry)| match &entry.row {
                Row::Message(message) => Some(self.render_entry(message, entry, index, cx)),
                _ => None,
            })
            .collect();
        let empty = messages.is_empty();
        div()
            .id("pinned-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(LIST_PADDING))
            .pb(px(LIST_PADDING))
            .overflow_y_scroll()
            .when(empty, |this| {
                this.child(
                    div()
                        .p(px(PADDING / 2.0))
                        .text_color(rgb(theme::MUTED))
                        .child(if self.pins.event_ids.is_empty() {
                            "This room has no pinned messages yet."
                        } else {
                            "Loading pinned messages"
                        }),
                )
            })
            .children(messages)
            .into_any_element()
    }

    fn render_entry(
        &self,
        message: &MessageRow,
        entry: &Entry,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let event_id = message.id.event_id().map(Arc::<str>::from);
        let unpin = message.id.clone();
        div()
            .id(("pinned", index))
            .flex()
            .gap(px(GAP * 2.0))
            .flex_none()
            .p(px(PADDING / 2.0))
            .rounded(px(theme::RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::FIELD)))
            .when_some(event_id, |this, event_id| {
                this.on_click(cx.listener(move |this, _, _, cx| {
                    this.jump_to_event(event_id.clone(), cx);
                    this.jumped_from_side(cx);
                }))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(GAP / 2.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(GAP * 2.0))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(message.sender_color))
                                    .child(people::name(
                                        &message.sender_id,
                                        &message.sender_name,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .gap(px(GAP))
                                    .text_size(px(theme::SMALL_TEXT_SIZE))
                                    .pb(theme::lift(theme::SMALL_TEXT_SIZE))
                                    .text_color(rgb(theme::MUTED))
                                    .child(entry.date.clone())
                                    .child(message.time.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::TEXT))
                            .line_clamp(3)
                            .text_ellipsis()
                            .child(entry.text.clone()),
                    ),
            )
            .when(self.may_here(|rights| rights.pin), |this| {
                this.child(
                    icon_button(("unpin", index), icons::PIN_OFF, "Unpin").on_click(cx.listener(
                        move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.client.pin(unpin.clone(), false);
                        },
                    )),
                )
            })
            .into_any_element()
    }
}

pub fn preview(message: &MessageRow) -> SharedString {
    match &message.content {
        Content::Image { .. } => "Image".into(),
        Content::Video(_) => "Video".into(),
        Content::Gallery(_) if message.plain.trim().is_empty() => "Album".into(),
        Content::Gallery(_) => flat(&message.plain),
        Content::Audio(audio) if audio.voice => "Voice message".into(),
        Content::Audio(audio) => audio.name.clone(),
        Content::File { name, .. } => name.clone(),
        Content::Notice(text) => text.clone(),
        Content::Deleted { .. } => "Message deleted.".into(),
        Content::Location { text, .. } => text.clone(),
        Content::Rich(_) => flat(&message.plain),
        Content::Poll(poll) => poll.question(),
    }
}

fn flat(text: &str) -> SharedString {
    without_small_marks(text)
        .replace(CODE_FENCE, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_text_is_one_line_without_code_fences() {
        assert_eq!(
            flat("Look:\n-# here\n```\nlet a = 1;\n```").as_ref(),
            "Look: here let a = 1;"
        );
    }
}
