use crate::zoom::px;
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, rgb};
use kova_core::{Role, Roles};

use crate::{
    icons, people, theme,
    ui::{self, ButtonKind},
};

use super::roles::{CHIP_GAP, FIELD_HEIGHT, LABEL_GAP, ROW_PADDING, role_row};
use super::{
    super::ChatView,
    directory::{group_digits, role_name},
    form,
    panel::{ServerPanel, panel},
};

const CHIP_HEIGHT: f32 = 28.0;
const CHIP_AVATAR: f32 = 20.0;
const CHIP_LIMIT: usize = 12;
const PICK_LIMIT: usize = 6;

pub(super) fn chip() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(CHIP_GAP))
        .h(px(CHIP_HEIGHT))
        .pl(px(LABEL_GAP))
        .pr(px(ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
}

impl ServerPanel {
    pub(super) fn render_people(
        &self,
        level: i64,
        roles: &Roles,
        manage: bool,
        view: &ChatView,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let default_role = level == Role::Member.level();
        let total = self.directory.level_count(level);
        let chips: Vec<Div> = self
            .directory
            .with_level(level)
            .take(CHIP_LIMIT)
            .map(|row| {
                let user_id = row.user().clone();
                let own = *user_id == *view.user_id;
                let removable = manage
                    && !default_role
                    && (!own || total > 1)
                    && roles.can_set_level(level, own, Role::Member.level());
                chip()
                    .child(view.avatars.render(row.avatar(), CHIP_AVATAR))
                    .child(people::name(&user_id, row.name().clone(), cx))
                    .when(removable, |this| {
                        this.child(
                            div()
                                .id(SharedString::from(user_id.clone()))
                                .cursor_pointer()
                                .text_color(rgb(theme::MUTED))
                                .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_member_level(user_id.clone(), Role::Member.level());
                                    cx.notify();
                                }))
                                .child(icons::CLOSE),
                        )
                    })
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(LABEL_GAP))
            .child(form::label("People with this role"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(CHIP_GAP))
                    .min_h(px(FIELD_HEIGHT))
                    .children(chips)
                    .when(total > CHIP_LIMIT, |this| {
                        this.child(
                            chip()
                                .text_color(rgb(theme::MUTED))
                                .child(format!("{} more", group_digits(total - CHIP_LIMIT))),
                        )
                    })
                    .when(
                        manage && !default_role && level <= roles.own_level,
                        |this| {
                            this.child(
                                ui::button("add-person", "Add", ButtonKind::Quiet)
                                    .px(px(LABEL_GAP))
                                    .text_size(px(theme::LABEL_TEXT_SIZE))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(panel) = panel(this) {
                                            panel.role_page.adding = !panel.role_page.adding;
                                            panel.directory.focus_search(window, cx);
                                        }
                                        cx.notify();
                                    })),
                            )
                        },
                    ),
            )
            .when(self.role_page.adding, |this| {
                this.child(self.render_picker(level, roles, view, cx))
            })
            .into_any_element()
    }

    fn render_picker(
        &self,
        level: i64,
        roles: &Roles,
        view: &ChatView,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let rows: Vec<AnyElement> = self
            .directory
            .matching()
            .filter(|row| {
                **row.user() != *view.user_id
                    && row.level() != level
                    && roles.can_set_level(row.level(), false, level)
            })
            .take(PICK_LIMIT)
            .enumerate()
            .map(|(index, row)| {
                let user_id = row.user().clone();
                role_row(("pick-person", index), false)
                    .gap(px(CHIP_GAP))
                    .child(view.avatars.render(row.avatar(), CHIP_AVATAR))
                    .child(div().flex_1().min_w_0().truncate().child(people::name(
                        &user_id,
                        row.name().clone(),
                        cx,
                    )))
                    .child(form::label(role_name(row.level(), Some(roles))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_member_level(user_id.clone(), level);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(LABEL_GAP))
            .child(self.directory.search_input().clone())
            .when(empty, |this| {
                this.child(form::help("No one here can get this role."))
            })
            .children(rows)
            .into_any_element()
    }
}
