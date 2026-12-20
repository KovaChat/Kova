use std::{ops::Range, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, Pixels, Point, SharedString, Window, div,
    point, prelude::*, relative, rgb, uniform_list,
};

use crate::{
    avatar::{Avatar, Avatars},
    icons, people,
    profile::{self, CARD_WIDTH, ProfileStore},
    skeleton, theme,
    ui::{icon_button, section_label},
};

use super::{
    super::{ChatView, server::ServerAction, side},
    rows::{Row, group_label},
};

const PADDING: f32 = 8.0;
const ROW_PADDING: f32 = 8.0;
const ROW_GAP: f32 = 10.0;
const ROW_HEIGHT: f32 = 30.0;
const AVATAR_SIZE: f32 = 24.0;
const STATUS_SIZE: f32 = 11.0;
const STATUS_LINE: f32 = 1.2;
const OFFLINE_OPACITY: f32 = 0.45;
const MEMBER: &str = "Member";

impl ChatView {
    pub fn member_count(&self) -> usize {
        self.roster.people.len() + self.crowd.total()
    }

    pub fn render_members(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.ask_for_roles();
        self.refresh_member_rows(cx);
        let others = match self.crowd.others() {
            0 => 0,
            others => others + 1,
        };
        let total = self.roster.rows.len() + others;
        let body = if !self.roster.loaded {
            skeleton::members()
        } else if total == 0 {
            div()
                .p(px(PADDING * 2.0))
                .text_color(rgb(theme::MUTED))
                .child("Nobody here matches.")
                .into_any_element()
        } else {
            uniform_list(
                "members",
                total,
                cx.processor(|this, range: Range<usize>, _, cx| this.render_member_rows(range, cx)),
            )
            .flex_1()
            .min_h_0()
            .px(px(PADDING))
            .pb(px(PADDING))
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(PADDING / 2.0))
                    .p(px(PADDING))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(theme::LABEL_TEXT_SIZE))
                            .child(self.roster.search.clone()),
                    )
                    .when(self.may_here(|rights| rights.invite), |this| {
                        this.child(
                            icon_button("members-invite", icons::ACCOUNT_PLUS, "Invite people")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if let Some(room_id) = this.open_room_id() {
                                        this.server_action(
                                            ServerAction::Invite { room_id },
                                            window,
                                            cx,
                                        )
                                    }
                                })),
                        )
                    }),
            )
            .child(body)
            .into_any_element()
    }

    fn render_member_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let local = self.roster.rows.len();
        self.show_crowd(
            range.start.saturating_sub(local + 1)..range.end.saturating_sub(local + 1),
            cx,
        );
        range
            .map(|position| match self.roster.rows.get(position) {
                Some(Row::Group(title)) => render_group(title.clone()),
                Some(Row::Person(index)) => {
                    let person = &self.roster.people[*index];
                    render_member(
                        &self.avatars,
                        &person.member.user_id,
                        &person.name,
                        &person.avatar,
                        cx,
                    )
                }
                None if position == local => render_group(group_label(MEMBER, self.crowd.others())),
                None => match self.crowd.row(position - local - 1) {
                    Some(row) => {
                        render_member(&self.avatars, row.user(), row.name(), row.avatar(), cx)
                    }
                    None => skeleton::member_row(AVATAR_SIZE, ROW_HEIGHT),
                },
            })
            .collect()
    }
}

fn render_group(title: SharedString) -> AnyElement {
    section_label()
        .flex()
        .items_end()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .pb(px(ROW_PADDING / 2.0))
        .child(title)
        .into_any_element()
}

fn beside(event: &MouseDownEvent, window: &Window) -> Point<Pixels> {
    let panel = window.viewport_size().width - px(side::MEMBERS_WIDTH);
    point(
        (panel - px(CARD_WIDTH + PADDING)).max(px(PADDING)),
        event.position.y,
    )
}

fn render_member(
    avatars: &Avatars,
    user_id: &Arc<str>,
    name: &SharedString,
    avatar: &Avatar,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let (menu_id, menu_name) = (user_id.clone(), name.clone());
    let (profile_id, seed) = (user_id.clone(), (name.clone(), avatar.clone()));
    let store = cx.global::<ProfileStore>();
    let info = store
        .presence_map()
        .and_then(|presence| presence.get(user_id));
    let offline = store.presence_map().is_some()
        && info.is_none_or(|info| info.presence == kith_core::Presence::Offline);
    let presence = info.map(|info| info.presence);
    let status = info
        .and_then(|info| info.status.clone())
        .filter(|_| !offline)
        .map(SharedString::from);
    div()
        .id(SharedString::from(user_id.clone()))
        .flex()
        .items_center()
        .w_full()
        .gap(px(ROW_GAP))
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .overflow_hidden()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::FIELD)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_member_menu(
                    menu_id.clone(),
                    Some(menu_name.clone()),
                    event.position,
                    window,
                    cx,
                )
            }),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.open_profile(
                    profile_id.clone(),
                    Some(seed.clone()),
                    beside(event, window),
                    window,
                    cx,
                )
            }),
        )
        .child(
            div()
                .flex_none()
                .when(offline, |this| this.opacity(OFFLINE_OPACITY))
                .child(profile::with_dot(
                    avatars.render(avatar, AVATAR_SIZE),
                    AVATAR_SIZE,
                    presence,
                    theme::SURFACE,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(status.is_some(), |this| {
                    this.line_height(relative(STATUS_LINE))
                })
                .child(
                    div()
                        .truncate()
                        .when(status.is_some(), |this| {
                            this.text_size(px(theme::LABEL_TEXT_SIZE))
                        })
                        .text_color(rgb(if offline {
                            theme::DIM
                        } else {
                            theme::sender_color(user_id)
                        }))
                        .child(people::name(user_id, name, cx)),
                )
                .children(status.map(|status| {
                    div()
                        .truncate()
                        .text_size(px(STATUS_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child(status)
                })),
        )
        .into_any_element()
}
