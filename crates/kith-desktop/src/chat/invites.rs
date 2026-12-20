use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, rgb};

use crate::{
    block_lists, icons, people, theme,
    ui::{ButtonKind, button},
};

use super::{
    ChatView,
    navigation::{InviteRow, RailPlace},
};

const PADDING: f32 = 16.0;
const GAP: f32 = 8.0;
const ROW_HEIGHT: f32 = 56.0;
const AVATAR_SIZE: f32 = 32.0;
const HEADER_HEIGHT: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Invites,
    Inbox,
    Devices,
}

impl ChatView {
    pub fn show_invite_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_place(RailPlace::Direct, false, window, cx);
        self.show_invites(cx);
    }

    pub fn show_invites(&mut self, cx: &mut Context<Self>) {
        self.leave_pages();
        self.close_room();
        self.show_page(Some(Page::Invites));
        cx.notify();
    }

    pub fn show_page(&mut self, page: Option<Page>) {
        if self.page == Some(Page::Inbox) && page != self.page {
            self.close_inbox();
        }
        self.page = page;
    }

    pub fn shown_page(&self) -> Option<Page> {
        self.page
            .filter(|_| self.place == RailPlace::Direct && self.open_room.is_none())
    }

    pub fn render_invites(&self, cx: &mut Context<Self>) -> AnyElement {
        let invites = &self.navigation.invites;
        if invites.is_empty() {
            return div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::MUTED))
                .child("No invites right now.")
                .into_any_element();
        }
        let split = invites
            .iter()
            .position(|invite| !invite.room.direct)
            .unwrap_or(invites.len());
        let (direct, rooms) = invites.split_at(split);
        div()
            .id("invites")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .py(px(GAP))
            .when(!direct.is_empty(), |this| {
                this.child(section("Direct messages")).children(
                    direct
                        .iter()
                        .enumerate()
                        .map(|(index, invite)| self.render_invite(index, invite, cx)),
                )
            })
            .when(!rooms.is_empty(), |this| {
                this.child(section("Rooms and spaces")).children(
                    rooms
                        .iter()
                        .enumerate()
                        .map(|(index, invite)| self.render_invite(split + index, invite, cx)),
                )
            })
            .into_any_element()
    }

    fn render_invite(
        &self,
        index: usize,
        invite: &InviteRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let room = &invite.room;
        let hidden = invite
            .inviter
            .as_ref()
            .and_then(|inviter| block_lists::person(inviter, cx))
            .or_else(|| block_lists::room(&room.id, cx))
            .filter(|_| !self.unhidden.contains(&room.id));
        let (accept, decline): (Arc<str>, Arc<str>) = (room.id.clone(), room.id.clone());
        let joining = self.pending_open.as_ref() == Some(&room.id);
        let avatar = match room.avatar.as_ref().filter(|_| hidden.is_none()) {
            Some(avatar) => self.avatars.render(avatar, AVATAR_SIZE),
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(AVATAR_SIZE))
                .bg(rgb(theme::SURFACE))
                .text_color(rgb(theme::DIM))
                .child(icons::CHANNEL)
                .into_any_element(),
        };
        let (title, details): (SharedString, SharedString) = match &hidden {
            Some(reason) => ("Hidden invite".into(), reason.clone()),
            None => (
                people::room_name(room.direct_user.as_deref(), &room.name, cx),
                match &invite.inviter {
                    Some(inviter) => format!("{}, from {inviter}", invite.kind).into(),
                    None => invite.kind.into(),
                },
            ),
        };
        div()
            .id(("invite", index))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(GAP * 1.5))
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(PADDING))
            .rounded(px(theme::RADIUS))
            .hover(|style| style.bg(rgb(theme::SURFACE)))
            .child(avatar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(theme::TEXT_BRIGHT))
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(details),
                    ),
            )
            .child(if joining {
                div()
                    .flex_none()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child("Joining")
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_none()
                    .gap(px(GAP))
                    .child(
                        button(("decline-invite", index), "Decline", ButtonKind::Plain).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.decline(decline.clone());
                                cx.notify();
                            }),
                        ),
                    )
                    .child(if hidden.is_some() {
                        button(("show-invite", index), "Show", ButtonKind::Plain).on_click(
                            cx.listener(move |this, _, _, cx| this.unhide(accept.clone(), cx)),
                        )
                    } else {
                        button(("accept-invite", index), "Accept", ButtonKind::Primary).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.open(&accept, window, cx);
                                cx.notify();
                            }),
                        )
                    })
                    .into_any_element()
            })
            .into_any_element()
    }
}

fn section(title: &'static str) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_end()
        .w_full()
        .h(px(HEADER_HEIGHT))
        .px(px(PADDING))
        .pb(px(GAP / 2.0))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_SECONDARY))
        .child(title)
}
