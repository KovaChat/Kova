use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, rgb};
use kith_core::{ThreadCommand, ThreadEntry};

use crate::{
    chat::ChatView,
    people,
    settings::Settings,
    theme,
    ui::{ButtonKind, button},
};

use super::summary::{Latest, render_latest, replies_label};

const LIST_PADDING: f32 = 8.0;
const GAP: f32 = 4.0;
const UNREAD_DOT: f32 = 6.0;
const DATE_FORMAT: &str = "%-d %b %Y";
const LATEST_FORMAT_24: &str = "%-d %b %H:%M";
const LATEST_FORMAT_12: &str = "%-d %b %-I:%M %p";

#[derive(Default)]
pub struct ThreadList {
    entries: Option<Vec<EntryRow>>,
    loaded: bool,
    more: bool,
}

struct EntryRow {
    root_id: Arc<str>,
    root: Latest,
    replies: SharedString,
    latest: Option<Latest>,
    unread: bool,
}

impl ThreadList {
    pub fn is_open(&self) -> bool {
        self.entries.is_some()
    }
}

impl ChatView {
    pub fn open_thread_list(&mut self) {
        self.thread_list = ThreadList {
            entries: Some(Vec::new()),
            loaded: false,
            more: false,
        };
        self.client.thread(ThreadCommand::ShowList(true));
    }

    pub fn close_thread_list(&mut self) -> bool {
        let open = self.thread_list.entries.take().is_some();
        if open {
            self.client.thread(ThreadCommand::ShowList(false));
        }
        open
    }

    pub(super) fn threads_loaded(
        &mut self,
        room_id: &str,
        threads: Vec<ThreadEntry>,
        more: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.is_showing(room_id) || !self.thread_list.is_open() {
            return;
        }
        let format = if cx.global::<Settings>().clock_24h {
            LATEST_FORMAT_24
        } else {
            LATEST_FORMAT_12
        };
        let zone = &self.zone;
        self.thread_list = ThreadList {
            entries: Some(
                threads
                    .into_iter()
                    .map(|thread| EntryRow {
                        root_id: thread.root_id,
                        root: Latest::new(thread.root, zone, DATE_FORMAT),
                        replies: replies_label(thread.replies),
                        latest: thread
                            .latest
                            .map(|latest| Latest::new(latest, zone, format)),
                        unread: thread.unread,
                    })
                    .collect(),
            ),
            loaded: true,
            more,
        };
        cx.notify();
    }

    pub fn render_thread_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.thread_list.entries.as_deref().unwrap_or_default();
        let empty = entries.is_empty();
        div()
            .id("thread-list-entries")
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
                        .p(px(LIST_PADDING))
                        .text_color(rgb(theme::MUTED))
                        .child(if self.thread_list.loaded {
                            "This room has no threads yet."
                        } else {
                            "Loading threads"
                        }),
                )
            })
            .children(
                entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| self.render_thread_entry(entry, index, cx)),
            )
            .when(self.thread_list.more && !empty, |this| {
                this.child(
                    button("thread-list-more", "Older threads", ButtonKind::Quiet).on_click(
                        cx.listener(|this, _, _, _| {
                            this.client.thread(ThreadCommand::LoadMoreThreads)
                        }),
                    ),
                )
            })
            .into_any_element()
    }

    fn render_thread_entry(
        &self,
        entry: &EntryRow,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let root_id = entry.root_id.clone();
        let root = &entry.root;
        div()
            .id(("thread-entry", index))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .flex_none()
            .p(px(LIST_PADDING))
            .rounded(px(theme::RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::FIELD)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_listed_thread(root_id.clone(), window, cx)
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP * 2.0))
                    .when(entry.unread, |this| {
                        this.child(
                            div()
                                .flex_none()
                                .size(px(UNREAD_DOT))
                                .rounded_full()
                                .bg(rgb(theme::TEXT_BRIGHT)),
                        )
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(root.color))
                            .child(people::name(&root.sender_id, &root.sender_name, cx)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(root.time.clone()),
                    ),
            )
            .child(
                div()
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_color(rgb(if entry.unread {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT
                    }))
                    .child(root.text.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP * 2.0))
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT))
                            .child(entry.replies.clone()),
                    )
                    .children(
                        entry
                            .latest
                            .as_ref()
                            .map(|latest| render_latest(self, latest, cx)),
                    ),
            )
            .into_any_element()
    }
}
