use std::ops::Range;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, SharedString, anchored, deferred, div,
    prelude::*, rgb, uniform_list,
};
use kova_core::{Membership, Moderation, Role, Roles};

use crate::{
    icons, people, skeleton, theme,
    ui::{menu_row, popover, tooltip},
};

use super::{
    super::{ChatView, rights::Rights},
    ServerAction,
    directory::{Directory, MemberRow, RoleMenu, role_name, role_options},
    form,
    panel::{Section, panel},
    shell::CONTENT_WIDTH,
};

const ROW_HEIGHT: f32 = 44.0;
const AVATAR_SIZE: f32 = 28.0;
const GAP: f32 = 8.0;
const ROLE_WIDTH: f32 = 120.0;
const ROLE_HEIGHT: f32 = 28.0;
const MENU_WIDTH: f32 = 200.0;
const MENU_PADDING: f32 = 6.0;
const SEARCH_WIDTH: f32 = 280.0;
const PAGE_RIGHT: f32 = 88.0;

impl Directory {
    pub fn render_members(
        &self,
        roles: Option<&Roles>,
        rights: Rights,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let may_invite = rights.allow(|rights| rights.invite);
        let mut filters: Vec<(Option<Role>, SharedString)> = vec![
            (None, "All".into()),
            (Some(Role::Admin), "Admins".into()),
            (Some(Role::Moderator), "Moderators".into()),
        ];
        if let Some(roles) = roles {
            filters.extend(
                roles
                    .custom
                    .iter()
                    .map(|role| (Some(Role::Custom(role.level)), role.name.clone().into())),
            );
        }
        filters.push((Some(Role::Member), "Members".into()));
        let list = uniform_list(
            "server-members",
            self.joined_count(),
            cx.processor(|this, range: Range<usize>, _, cx| {
                let client = this.client.clone();
                if let Some(panel) = panel(this) {
                    panel.directory.show(&range, &client);
                }
                render_rows(this, range, Section::Members, cx)
            }),
        )
        .flex_1();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(GAP))
            .mr(px(PAGE_RIGHT))
            .max_w(px(CONTENT_WIDTH))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP * 2.0))
                    .child(
                        div()
                            .w(px(SEARCH_WIDTH))
                            .flex_none()
                            .child(self.search.clone()),
                    )
                    .child(div().flex_1())
                    .when(may_invite, |this| this.child(invite_button(cx))),
            )
            .child(form::choices(
                "member-filter",
                "",
                &filters,
                self.filter,
                true,
                |this, filter| {
                    if let Some(panel) = panel(this) {
                        panel.directory.filter = filter;
                        panel.directory.refilter();
                    }
                },
                cx,
            ))
            .child(div().flex().flex_col().flex_1().min_h_0().child(list))
            .into_any_element()
    }

    pub fn render_moderation(
        &self,
        section: Section,
        rights: Rights,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let may_invite = rights.allow(|rights| rights.invite);
        let (count, empty) = match section {
            Section::Bans => (self.banned.len(), "No one is banned."),
            _ => (self.invited.len(), "No pending invites."),
        };
        let content = if count == 0 {
            div()
                .py(px(GAP))
                .text_color(rgb(theme::MUTED))
                .child(if self.loading {
                    "Loading members."
                } else {
                    empty
                })
                .into_any_element()
        } else {
            uniform_list(
                "server-moderation",
                count,
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    render_rows(this, range, section, cx)
                }),
            )
            .flex_1()
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(GAP))
            .mr(px(PAGE_RIGHT))
            .max_w(px(CONTENT_WIDTH))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(SEARCH_WIDTH))
                            .flex_none()
                            .child(self.search.clone()),
                    )
                    .child(div().flex_1())
                    .when(section == Section::Invites && may_invite, |this| {
                        this.child(invite_button(cx))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .when(count > 0, |this| this.flex_1())
                    .min_h_0()
                    .child(content),
            )
            .into_any_element()
    }

    pub fn render_role_menu(
        &self,
        roles: Option<&Roles>,
        cx: &mut Context<ChatView>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let roles = roles?;
        let items = role_options(Some(roles))
            .into_iter()
            .filter(|(level, _)| {
                *level == menu.level || roles.can_set_level(menu.level, menu.own, *level)
            })
            .enumerate()
            .map(|(index, (level, name))| {
                let allowed = level != menu.level;
                let user_id = menu.user_id.clone();
                menu_row(
                    ("role-option", index),
                    level == menu.level,
                    theme::TEXT_SECONDARY,
                )
                .when(allowed, |this| {
                    this.on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(panel) = panel(this) {
                            panel.directory.menu = None;
                        }
                        this.set_member_level(user_id.clone(), level);
                        cx.notify();
                    }))
                })
                .child(name)
            });
        Some(
            deferred(
                anchored().position(menu.position).child(
                    popover("role-menu")
                        .w(px(MENU_WIDTH))
                        .p(px(MENU_PADDING))
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            if let Some(panel) = panel(this) {
                                panel.directory.menu = None;
                            }
                            cx.notify();
                        }))
                        .children(items),
                ),
            )
            .into_any_element(),
        )
    }
}

fn render_rows(
    view: &mut ChatView,
    range: Range<usize>,
    section: Section,
    cx: &mut Context<ChatView>,
) -> Vec<AnyElement> {
    let Some(panel) = view.server.panel() else {
        return Vec::new();
    };
    let directory = &panel.directory;
    let roles = panel.roles.as_ref();
    let own_user = view.user_id.clone();
    let row_at = |position: usize| match section {
        Section::Bans => Some(&directory.rows[*directory.banned.get(position)?]),
        Section::Invites => Some(&directory.rows[*directory.invited.get(position)?]),
        _ => directory.joined_row(position),
    };
    let busy = panel.status.busy;
    let may_invite = panel.rights(view).allow(|rights| rights.invite);
    range
        .map(|position| {
            let Some(row) = row_at(position) else {
                return skeleton::member_row(AVATAR_SIZE, ROW_HEIGHT);
            };
            let own = row.user_id == own_user;
            let actions = match section {
                Section::Bans => unban_button(position, row, roles, busy, cx)
                    .into_iter()
                    .collect(),
                Section::Invites if row.member.membership == Membership::Knocking => {
                    answer_buttons(position, row, roles, may_invite, busy, cx)
                }
                Section::Invites => revoke_button(position, row, roles, busy, cx)
                    .into_iter()
                    .collect(),
                _ => member_actions(position, row, roles, own, busy, cx),
            };
            let detail: SharedString = match (section, &row.member.reason) {
                (Section::Bans, Some(reason)) => reason.clone().into(),
                (Section::Bans, None) => "No reason given".into(),
                (Section::Invites, reason) => match (row.member.membership, reason) {
                    (Membership::Knocking, Some(reason)) => {
                        format!("Asks to join: {reason}").into()
                    }
                    (Membership::Knocking, None) => "Asks to join".into(),
                    _ => row.user_id.clone(),
                },
                _ => row.user_id.clone(),
            };
            div()
                .id(("server-member", position))
                .w_full()
                .flex()
                .items_center()
                .gap(px(GAP))
                .h(px(ROW_HEIGHT))
                .px(px(GAP))
                .rounded(px(theme::RADIUS))
                .hover(|style| style.bg(rgb(theme::SURFACE)))
                .child(view.avatars.render(row.avatar(), AVATAR_SIZE))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex_none()
                                .max_w_1_2()
                                .truncate()
                                .text_color(rgb(theme::TEXT))
                                .child(people::name(&row.member.user_id, row.name().clone(), cx)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(theme::MUTED))
                                .child(detail),
                        ),
                )
                .children(actions)
                .into_any_element()
        })
        .collect()
}

fn member_actions(
    position: usize,
    row: &MemberRow,
    roles: Option<&Roles>,
    own: bool,
    busy: bool,
    cx: &mut Context<ChatView>,
) -> Vec<AnyElement> {
    let level = row.member.power_level;
    let can_change = roles.is_some_and(|roles| {
        role_options(Some(roles))
            .iter()
            .any(|(option, _)| *option != level && roles.can_set_level(level, own, *option))
    });
    let can_kick = !own && roles.is_some_and(|roles| roles.can_kick(level));
    let can_ban = !own && roles.is_some_and(|roles| roles.can_ban(level));
    let user_id = row.member.user_id.clone();
    let role = div()
        .id(("member-role", position))
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(GAP / 2.0))
        .w(px(ROLE_WIDTH))
        .px(px(GAP))
        .h(px(ROLE_HEIGHT))
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .child(div().min_w_0().truncate().child(role_name(level, roles)))
        .when(can_change, |this| {
            let user_id = user_id.clone();
            this.rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .tooltip(tooltip("Change role"))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::SELECTED)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(panel) = panel(this).filter(|panel| !panel.status.busy) {
                            panel.directory.menu = Some(RoleMenu {
                                user_id: user_id.clone(),
                                level,
                                own,
                                position: event.position,
                            });
                        }
                        cx.notify();
                    }),
                )
                .child(div().flex_none().child(icons::CHEVRON_DOWN))
        })
        .into_any_element();
    let kick_user = user_id.clone();
    let name = people::name(&user_id, row.name().clone(), cx);
    let kick_name = name.clone();
    let kick = form::icon_button(
        ("kick", position),
        icons::ACCOUNT_REMOVE,
        "Remove",
        !busy,
        Box::new(move |this, window, cx| {
            this.ask_in_panel(
                kick_user.clone(),
                kick_name.clone(),
                Moderation::Kick,
                window,
                cx,
            )
        }),
        cx,
    );
    let ban = form::icon_button(
        ("ban", position),
        icons::BAN,
        "Ban",
        !busy,
        Box::new(move |this, window, cx| {
            this.ask_in_panel(user_id.clone(), name.clone(), Moderation::Ban, window, cx)
        }),
        cx,
    );
    let shown = |right: fn(&Roles) -> i64, allowed: bool, button: AnyElement| {
        let any = roles.is_some_and(|roles| roles.own_level >= right(roles));
        any.then(|| {
            div()
                .when(!allowed, |this| this.invisible())
                .child(button)
                .into_any_element()
        })
    };
    [
        Some(role),
        shown(|roles| roles.kick, can_kick, kick),
        shown(|roles| roles.ban, can_ban, ban),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn unban_button(
    position: usize,
    row: &MemberRow,
    roles: Option<&Roles>,
    busy: bool,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    let allowed =
        roles.is_some_and(|roles| roles.own_level >= roles.ban && roles.own_level >= roles.kick);
    let user_id = row.member.user_id.clone();
    allowed.then(|| {
        form::button(
            ("unban", position),
            "Unban",
            false,
            !busy,
            Box::new(move |this, _, _| this.moderate(user_id.clone(), Moderation::Unban)),
            cx,
        )
    })
}

fn answer_buttons(
    position: usize,
    row: &MemberRow,
    roles: Option<&Roles>,
    may_invite: bool,
    busy: bool,
    cx: &mut Context<ChatView>,
) -> Vec<AnyElement> {
    let may_decline = roles.is_some_and(|roles| roles.can_kick(row.member.power_level));
    let (accepted, declined) = (row.member.user_id.clone(), row.member.user_id.clone());
    let accept = may_invite.then(|| {
        form::button(
            ("accept", position),
            "Let in",
            false,
            !busy,
            Box::new(move |this, _, _| this.let_in(accepted.clone())),
            cx,
        )
    });
    let decline = may_decline.then(|| {
        form::button(
            ("decline", position),
            "Decline",
            false,
            !busy,
            Box::new(move |this, _, _| this.moderate(declined.clone(), Moderation::Kick)),
            cx,
        )
    });
    [accept, decline].into_iter().flatten().collect()
}

fn revoke_button(
    position: usize,
    row: &MemberRow,
    roles: Option<&Roles>,
    busy: bool,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    let allowed = roles.is_some_and(|roles| roles.can_kick(row.member.power_level));
    let user_id = row.member.user_id.clone();
    allowed.then(|| {
        form::button(
            ("revoke", position),
            "Withdraw",
            false,
            !busy,
            Box::new(move |this, _, _| this.moderate(user_id.clone(), Moderation::Kick)),
            cx,
        )
    })
}

fn invite_button(cx: &mut Context<ChatView>) -> AnyElement {
    form::button(
        "panel-invite",
        "Invite people",
        false,
        true,
        Box::new(|this, window, cx| {
            if let Some(room_id) = panel(this).map(|panel| panel.room_id.clone()) {
                this.server_action(ServerAction::Invite { room_id }, window, cx)
            }
        }),
        cx,
    )
}
