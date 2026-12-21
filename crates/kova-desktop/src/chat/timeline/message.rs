use crate::zoom::px;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, MouseDownEvent, SharedString, div, prelude::*,
    relative, rgb,
};
use kova_core::{AlbumPart, SendState};

use crate::{icons, people, settings::Settings, theme, ui::tooltip};

use super::{
    MessageRow, ROW_PADDING_X,
    actions::{render_reactions, render_toolbar},
    album, content, history,
    receipts::{read_label, reader_name},
};
use crate::chat::{
    ChatView,
    thread::{THREAD_ROWS, render_summary},
};

pub const GROUP: &str = "message";
const GROUP_GAP: f32 = 14.0;
const COMPACT_GROUP_GAP: f32 = 6.0;
const DAY_GAP: f32 = 4.0;
const LINE_GAP: f32 = 1.0;
const HEADER_GAP: f32 = 7.0;
const HEADER_LINE_HEIGHT: f32 = 1.3;
const AVATAR_SIZE: f32 = 36.0;
const AVATAR_TOP: f32 = 2.0;
const AVATAR_GAP: f32 = 12.0;
const SIDE_TIME_SIZE: f32 = 10.0;
const SIDE_TIME_TOP: f32 = 4.0;
const HEADER_TIME_SIZE: f32 = 11.0;
const HIDDEN_GAP: f32 = 8.0;
const REPLY_INDENT: f32 = 10.0;
pub(super) const STATUS_WIDTH: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Day,
    Group,
    Same,
}

impl Start {
    pub fn gap(self, compact: bool) -> f32 {
        match (self, compact) {
            (Self::Day, _) => DAY_GAP,
            (Self::Group, true) => COMPACT_GROUP_GAP,
            (Self::Group, false) => GROUP_GAP,
            (Self::Same, _) => LINE_GAP,
        }
    }
}

pub fn side_time(time: SharedString) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .justify_end()
        .w(px(AVATAR_SIZE))
        .pt(px(SIDE_TIME_TOP))
        .text_size(px(SIDE_TIME_SIZE))
        .text_color(rgb(theme::DIM))
        .invisible()
        .group_hover(GROUP, |style| style.visible())
        .child(time)
        .into_any_element()
}

fn render_hidden(index: usize, reason: SharedString, cx: &mut Context<ChatView>) -> AnyElement {
    div()
        .flex()
        .w_full()
        .gap(px(HIDDEN_GAP))
        .pl(px(ROW_PADDING_X + AVATAR_SIZE + AVATAR_GAP))
        .pr(px(ROW_PADDING_X))
        .pt(px(COMPACT_GROUP_GAP))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(div().min_w_0().truncate().child(reason))
        .child(
            div()
                .id(("show-hidden", index))
                .flex_none()
                .underline()
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(theme::TEXT)))
                .on_click(cx.listener(move |this, _, _, cx| this.unhide_run(index, cx)))
                .child("Show"),
        )
        .into_any_element()
}

pub fn render(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    start: Start,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    if matches!(row.album, Some(AlbumPart::Middle | AlbumPart::Last)) {
        return div().into_any_element();
    }
    let is_album = row.album.is_some();
    if let Some(reason) = view.hidden_reason(row, cx) {
        return if view.follows_hidden(index, cx) {
            div().into_any_element()
        } else {
            render_hidden(index, reason, cx)
        };
    }
    let first_in_group = start != Start::Same;
    let targeted = view.is_target(&row.id);
    let mark = if targeted {
        1.0
    } else {
        view.marks.highlighted(&row.id)
    };
    let settings = cx.global::<Settings>();
    let (show_avatars, compact) = (settings.show_avatars, settings.compact);
    let gutter = match (show_avatars, first_in_group) {
        (false, _) => div().into_any_element(),
        (true, true) => {
            let (user_id, seed) = (
                row.sender_id.clone(),
                (row.sender_name.clone(), row.avatar.clone()),
            );
            div()
                .id("avatar")
                .flex_none()
                .mt(px(AVATAR_TOP))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_profile(
                            user_id.clone(),
                            Some(seed.clone()),
                            event.position,
                            window,
                            cx,
                        )
                    }),
                )
                .child(view.avatars.render(&row.avatar, AVATAR_SIZE))
                .into_any_element()
        }
        (true, false) => side_time(row.time.clone()),
    };
    let gap = start.gap(compact);
    let message = div()
        .id(("message", index))
        .group(GROUP)
        .w_full()
        .relative()
        .flex()
        .flex_col()
        .px(px(ROW_PADDING_X))
        .when(mark > 0.0 || row.mentions_me, |this| {
            let plain = if row.mentions_me {
                theme::FIELD
            } else {
                theme::BACKGROUND
            };
            this.bg(rgb(plain).blend(rgb(theme::SELECTED).alpha(mark)))
        })
        .when(mark == 0.0 && !row.mentions_me, |this| {
            this.hover(|style| style.bg(rgb(theme::SURFACE)))
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_message_menu(index, event.position, window, cx)
            }),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.start_selection(index, event, cx)
            }),
        )
        .child(
            div()
                .flex()
                .gap(px(AVATAR_GAP))
                .child(gutter)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .when(first_in_group, |this| this.child(render_header(row, cx)))
                        .children(row.reply.as_ref().map(|reply| {
                            let name = match &reply.sender_id {
                                Some(user_id) => people::name(user_id, &reply.sender_name, cx),
                                None => reply.sender_name.clone(),
                            };
                            let original = reply.event_id.clone();
                            div()
                                .id(("reply", index))
                                .flex()
                                .cursor_pointer()
                                .hover(|style| style.text_color(rgb(theme::TEXT)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.jump_to_event(original.clone(), cx)
                                }))
                                .pl(px(REPLY_INDENT))
                                .pb(px(LINE_GAP))
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(theme::MUTED))
                                .child(div().flex_none().child("Reply to\u{a0}"))
                                .child(div().flex_none().child(name))
                                .child(div().flex_none().child(":\u{a0}"))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(reply.text.clone()),
                                )
                        }))
                        .children(content::render_forwarded(row))
                        .children(history::render(view, row, index, cx))
                        .when(is_album, |this| this.child(album::render(view, index, cx)))
                        .when(
                            !is_album && !super::super::embed::hides_text(view, row),
                            |this| this.child(content::render(view, row, index, cx)),
                        )
                        .children(super::super::embed::render_all(view, row, index, cx))
                        .children(
                            (!is_album)
                                .then(|| content::render_footer(view, row, index, cx))
                                .flatten(),
                        )
                        .when(!is_album && !row.reactions.is_empty(), |this| {
                            this.child(render_reactions(view, &row.reactions, index, cx))
                        })
                        .children(
                            (!is_album)
                                .then(|| thread_summary(view, row, index, cx))
                                .flatten(),
                        ),
                )
                .children(match album::last(view, index).filter(|_| is_album) {
                    Some((last, row)) => render_status(view, row, last, cx),
                    None => render_status(view, row, index, cx),
                }),
        )
        .when(!is_album, |this| {
            this.child(render_toolbar(view, row, index, cx))
        });
    div().w_full().pt(px(gap)).child(message).into_any_element()
}

fn render_status(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    if let Some(warning) = row.warning {
        return Some(
            div()
                .id(("warning", index))
                .flex_none()
                .w(px(STATUS_WIDTH))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .tooltip(tooltip(warning))
                .child(icons::SHIELD_ALERT)
                .into_any_element(),
        );
    }
    if !row.own {
        return None;
    }
    let main = index < THREAD_ROWS;
    let read = main && view.receipts.is_read(index);
    let (icon, color) = match row.state {
        SendState::Sending => (icons::CLOCK, theme::DIM),
        SendState::Failed => (icons::ALERT_CIRCLE, theme::ERROR),
        SendState::Sent if read => (icons::CHECK_ALL, theme::TEXT_SECONDARY),
        SendState::Sent => (icons::CHECK, theme::MUTED),
    };
    let always = row.state != SendState::Sent || (main && view.receipts.is_last_own(index));
    let status = div()
        .id(("receipt", index))
        .flex_none()
        .w(px(STATUS_WIDTH))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(color))
        .when(!always, |this| {
            this.invisible().group_hover(GROUP, |style| style.visible())
        })
        .child(icon);
    let status = match row.state {
        SendState::Sending => status.tooltip(tooltip("Sending")),
        SendState::Failed => status.tooltip(tooltip("Couldn't send")),
        SendState::Sent if read => {
            let (readers, chat) = (view.receipts.readers(), cx.entity().downgrade());
            status.tooltip(move |window, cx| {
                let label = read_label(&readers, index, |user_id| {
                    let member = chat
                        .upgrade()
                        .and_then(|chat| chat.read(cx).member_name(user_id));
                    reader_name(user_id, member, cx)
                });
                tooltip(label)(window, cx)
            })
        }
        SendState::Sent => status.tooltip(tooltip("Sent")),
    };
    Some(status.into_any_element())
}

pub(super) fn thread_summary(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    let summary = row.thread.as_ref().filter(|_| index < THREAD_ROWS)?;
    let root_id = row.id.event_id()?.into();
    Some(render_summary(view, summary, root_id, index, cx))
}

fn render_header(row: &MessageRow, cx: &mut Context<ChatView>) -> impl IntoElement {
    let user_id = row.sender_id.clone();
    let name = row.sender_name.clone();
    let nicknamed = people::nickname(&row.sender_id, cx).is_some();
    let (profile_id, seed) = (
        row.sender_id.clone(),
        (row.sender_name.clone(), row.avatar.clone()),
    );
    div()
        .flex()
        .items_baseline()
        .gap(px(HEADER_GAP))
        .line_height(relative(HEADER_LINE_HEIGHT))
        .child(
            div()
                .id("sender")
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(row.sender_color))
                .cursor_pointer()
                .hover(|style| style.underline())
                .when(nicknamed, |this| {
                    this.tooltip(tooltip(row.sender_name.clone()))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_profile(
                            profile_id.clone(),
                            Some(seed.clone()),
                            event.position,
                            window,
                            cx,
                        )
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_member_menu(
                            user_id.clone(),
                            Some(name.clone()),
                            event.position,
                            window,
                            cx,
                        )
                    }),
                )
                .child(people::name(&row.sender_id, &row.sender_name, cx)),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(HEADER_TIME_SIZE))
                .pb(theme::lift(HEADER_TIME_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(row.time.clone()),
        )
}
