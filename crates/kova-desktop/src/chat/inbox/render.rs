use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Stateful, StyledText, div, list,
    prelude::*, rgb,
};

use crate::{
    icons, people, skeleton, theme,
    ui::{ButtonKind, button, icon_button, section_label, tab, tooltip},
};

use super::{
    super::{ChatView, header, search::Status},
    CONTEXT, MarkInboxRead, NextEntry, OpenEntry, PreviousEntry,
    rows::{Entry, Row},
};

const WIDTH: f32 = 760.0;
const PADDING: f32 = 20.0;
const GAP: f32 = 8.0;
const DAY_TOP: f32 = 20.0;
const ROOM_TOP: f32 = 12.0;
const HEAD_HEIGHT: f32 = 32.0;
const ROOM_PICTURE: f32 = 20.0;
const SENDER_PICTURE: f32 = 28.0;
const DOT_SIZE: f32 = 6.0;
const DOT_LINE: f32 = 20.0;
const TEXT_LINES: usize = 2;
const TABS: [(&str, bool); 2] = [("Mentions", true), ("All", false)];
const NO_MENTIONS: &str = "Nobody needs you right now. Mentions, replies to you and your keywords from all rooms show up here.";
const NO_MESSAGES: &str = "Nothing new yet. Messages that notify you show up here.";

impl ChatView {
    pub fn render_inbox_header(&self, bar: Div, cx: &mut Context<Self>) -> Div {
        let unread = self.inbox.rows.blocks.iter().any(|block| block.unread)
            || self
                .navigation
                .rail
                .iter()
                .any(|item| item.unread || item.mentions > 0);
        bar.child(header::title("Inbox".into()).mr(px(GAP)))
            .children(TABS.map(|(label, mentions_only)| {
                tab(label, label, self.inbox.mentions_only == mentions_only).on_click(cx.listener(
                    move |this, _, window, cx| {
                        window.focus(&this.inbox.focus, cx);
                        this.load_inbox(mentions_only, cx);
                    },
                ))
            }))
            .child(div().flex_1())
            .when(unread && self.is_compact(), |this| {
                this.child(
                    icon_button(
                        "inbox-read",
                        icons::CHECK_ALL,
                        "Mark all as read (Shift+Esc)",
                    )
                    .tab_index(0)
                    .on_click(cx.listener(|this, _, _, cx| this.mark_everything_read(cx))),
                )
            })
            .when(unread && !self.is_compact(), |this| {
                this.child(
                    quiet("inbox-read", "Mark all as read")
                        .tooltip(tooltip("Shift+Esc"))
                        .on_click(cx.listener(|this, _, _, cx| this.mark_everything_read(cx))),
                )
            })
    }

    pub fn render_inbox(&self, cx: &mut Context<Self>) -> AnyElement {
        let inbox = &self.inbox;
        let empty = inbox.rows.list.is_empty();
        let failed = match &inbox.status {
            Status::Failed(text) => Some(text.clone()),
            Status::Loading | Status::Ready => None,
        };
        let loads = matches!(inbox.status, Status::Loading);
        div()
            .id("inbox")
            .key_context(CONTEXT)
            .track_focus(&inbox.focus)
            .on_action(cx.listener(|this, _: &NextEntry, _, cx| this.step_inbox(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousEntry, _, cx| this.step_inbox(false, cx)))
            .on_action(cx.listener(|this, _: &MarkInboxRead, _, cx| this.mark_everything_read(cx)))
            .on_action(cx.listener(|this, _: &OpenEntry, window, cx| {
                if let Some(index) = this.inbox.selected_row {
                    this.open_inbox_entry(index, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .when(empty && loads, |this| this.child(skeleton::messages()))
            .when(empty && !loads && failed.is_none(), |this| {
                this.child(empty_text(if inbox.mentions_only {
                    NO_MENTIONS
                } else {
                    NO_MESSAGES
                }))
            })
            .when(!empty, |this| {
                this.child(
                    list(
                        inbox.list.clone(),
                        cx.processor(|this, index: usize, _, cx| this.render_inbox_row(index, cx)),
                    )
                    .flex_1()
                    .min_h_0()
                    .pb(px(PADDING)),
                )
            })
            .when(loads && !empty, |this| {
                this.child(line("Loading more".into(), theme::MUTED))
            })
            .children(failed.map(|text| {
                line(text, theme::ERROR)
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .child(quiet("inbox-retry", "Try again").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.request_inbox();
                            cx.notify();
                        },
                    )))
            }))
            .into_any_element()
    }

    fn render_inbox_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = match self.inbox.rows.list.get(index) {
            Some(Row::Day(label)) => section_label()
                .px(px(GAP))
                .pt(px(DAY_TOP))
                .child(label.clone())
                .into_any_element(),
            Some(Row::Room(block)) => self.render_inbox_room(*block, cx),
            Some(Row::Entry(_)) => match self.inbox.rows.entry(index) {
                Some(entry) => self.render_inbox_entry(index, entry, cx),
                None => return div().into_any_element(),
            },
            None => return div().into_any_element(),
        };
        div()
            .w_full()
            .px(px(PADDING - GAP))
            .child(div().w_full().max_w(px(WIDTH)).child(row))
            .into_any_element()
    }

    fn render_inbox_room(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.inbox.rows.blocks.get(index) else {
            return div().into_any_element();
        };
        let place = &block.place;
        let selected = self
            .inbox
            .selected_row
            .and_then(|row| self.inbox.rows.entry(row))
            .map(|entry| entry.block);
        let shown = self.inbox.hovered == Some(index) || selected == Some(index);
        let room_id = place.room_id.clone();
        let picture = match &place.avatar {
            Some(avatar) => self.avatars.render(avatar, ROOM_PICTURE),
            None => div()
                .flex()
                .flex_none()
                .justify_center()
                .w(px(ROOM_PICTURE))
                .text_color(rgb(theme::MUTED))
                .child(icons::CHANNEL)
                .into_any_element(),
        };
        div()
            .id(("inbox-room", index))
            .flex()
            .items_center()
            .gap(px(GAP))
            .h(px(HEAD_HEIGHT))
            .mt(px(ROOM_TOP))
            .px(px(GAP))
            .on_hover(self.follows_hover(index, cx))
            .child(picture)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT_BRIGHT))
                    .child(place.name.clone()),
            )
            .children(place.space.clone().map(|space| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child(space)
            }))
            .child(div().flex_1())
            .when(block.unread, |this| {
                this.child(
                    quiet(("inbox-room-read", index), "Mark as read")
                        .opacity(if shown { 1.0 } else { 0.0 })
                        .focus_visible(|style| style.opacity(1.0).underline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.mark_inbox_read(vec![room_id.clone()], cx)
                        })),
                )
            })
            .into_any_element()
    }

    fn render_inbox_entry(
        &self,
        index: usize,
        entry: &Entry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let direct = entry.place.direct;
        let small = |text: SharedString| {
            div()
                .flex_none()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let text = div()
            .min_w_0()
            .line_clamp(TEXT_LINES)
            .text_ellipsis()
            .text_color(rgb(if entry.unread {
                theme::TEXT
            } else {
                theme::TEXT_SECONDARY
            }))
            .child(StyledText::new(entry.text.clone()).with_highlights(entry.highlights.clone()));
        let head = div()
            .flex()
            .items_baseline()
            .gap(px(GAP))
            .min_w_0()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(entry.sender_color))
                    .child(people::name(
                        &entry.sender_id,
                        entry.sender_name.clone(),
                        cx,
                    )),
            )
            .child(small(entry.time.clone()).pb(theme::lift(theme::SMALL_TEXT_SIZE)))
            .children(entry.note.clone().map(|note| {
                small(note)
                    .flex_shrink_1()
                    .min_w_0()
                    .truncate()
                    .pb(theme::lift(theme::SMALL_TEXT_SIZE))
            }));
        div()
            .id(("inbox-entry", index))
            .w_full()
            .flex()
            .gap(px(GAP))
            .px(px(GAP))
            .py(px(GAP / 2.0))
            .rounded(px(theme::RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::FIELD)))
            .when(
                self.inbox.selected.as_ref() == Some(&entry.event_id),
                |this| this.bg(rgb(theme::FIELD)),
            )
            .on_hover(self.follows_hover(entry.block, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_inbox_entry(index, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(ROOM_PICTURE))
                    .h(px(DOT_LINE))
                    .when(entry.unread, |this| {
                        this.child(
                            div()
                                .size(px(DOT_SIZE))
                                .rounded_full()
                                .bg(rgb(theme::TEXT_BRIGHT)),
                        )
                    }),
            )
            .map(|this| {
                if direct {
                    this.child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_baseline()
                            .gap(px(GAP))
                            .child(text)
                            .child(
                                small(entry.time.clone()).pb(theme::lift(theme::SMALL_TEXT_SIZE)),
                            ),
                    )
                } else {
                    this.child(self.avatars.render(&entry.avatar, SENDER_PICTURE))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(head)
                                .child(text.w_full()),
                        )
                }
            })
            .into_any_element()
    }

    fn follows_hover(
        &self,
        block: usize,
        cx: &mut Context<Self>,
    ) -> impl Fn(&bool, &mut gpui::Window, &mut gpui::App) + 'static {
        cx.listener(move |this, hovered: &bool, _, cx| {
            let next = hovered.then_some(block);
            let leaves = !hovered && this.inbox.hovered != Some(block);
            if this.inbox.hovered != next && !leaves {
                this.inbox.hovered = next;
                cx.notify();
            }
        })
    }
}

fn quiet(id: impl Into<gpui::ElementId>, label: &'static str) -> Stateful<Div> {
    button(id, label, ButtonKind::Quiet)
        .tab_index(0)
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .focus_visible(|style| style.text_color(rgb(theme::TEXT_BRIGHT)).underline())
}

fn empty_text(text: &'static str) -> Div {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .px(px(PADDING))
        .child(
            div()
                .max_w(px(WIDTH / 2.0))
                .text_center()
                .text_color(rgb(theme::MUTED))
                .child(text),
        )
}

fn line(text: SharedString, color: u32) -> Div {
    div()
        .flex_none()
        .px(px(PADDING))
        .py(px(GAP))
        .text_color(rgb(color))
        .child(text)
}
