use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, Entity, SharedString, Stateful, Window, div, prelude::*, rgb,
};
use kova_core::{CustomRole, Permission, Role, Roles, ServerCommand};

use crate::{
    input::TextInput,
    theme,
    ui::{self, ButtonKind, section_label},
};

use super::{
    super::ChatView,
    directory::{group_digits, role_name, role_options},
    form,
    panel::{ServerPanel, panel},
    permissions::{permission_text, validate_role},
    space_wide::Spread,
    text_input,
};

const LIST_WIDTH: f32 = 220.0;
const DETAIL_WIDTH: f32 = 560.0;
const COLUMN_GAP: f32 = 40.0;
const ROW_HEIGHT: f32 = 38.0;
pub(super) const ROW_PADDING: f32 = 10.0;
const CREATE_HEIGHT: f32 = 34.0;
const CREATE_TOP: f32 = 12.0;
const FIELD_GAP: f32 = 20.0;
pub(super) const LABEL_GAP: f32 = 6.0;
const LEVEL_WIDTH: f32 = 100.0;
pub(super) const FIELD_HEIGHT: f32 = 36.0;
pub(super) const CHIP_GAP: f32 = 8.0;
const PERMISSION_PADDING: f32 = 9.0;
const PERMISSION_GAP: f32 = 16.0;
const BOTTOM: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shown {
    Role(i64),
    New,
    Events,
}

pub struct RolesPage {
    shown: Shown,
    pub(super) adding: bool,
    name: Entity<TextInput>,
    level: Entity<TextInput>,
}

impl RolesPage {
    pub fn new(window: &mut Window, cx: &mut Context<ChatView>) -> Self {
        Self {
            shown: Shown::Role(Role::Admin.level()),
            adding: false,
            name: text_input("Role name", false, window, cx),
            level: text_input("1 to 99", false, window, cx),
        }
    }

    pub fn inputs(&self) -> [&Entity<TextInput>; 2] {
        [&self.name, &self.level]
    }

    fn show(&mut self, shown: Shown, name: &str, window: &mut Window, cx: &mut Context<ChatView>) {
        self.shown = shown;
        self.adding = false;
        self.name
            .update(cx, |input, cx| input.set_text(name, window, cx));
        self.level.update(cx, |input, cx| input.clear(window, cx));
    }
}

impl ServerPanel {
    pub fn render_roles(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let Some(roles) = &self.roles else {
            return form::help("Loading the roles.");
        };
        let manage = !self.status.busy && roles.own_level >= roles.change_levels;
        let names = self.server_id.as_ref().unwrap_or(&self.room_id);
        let manage_names = roles.own_level >= roles.change_levels
            && view
                .rights_in(names)
                .allow(|rights| rights.set_custom_roles);
        let detail = match self.role_page.shown {
            Shown::New if !manage_names => {
                self.render_role(Role::Admin.level(), roles, manage, false, view, cx)
            }
            Shown::Role(level) => self.render_role(level, roles, manage, manage_names, view, cx),
            Shown::New => self.render_new_role(roles, !self.status.busy, cx),
            Shown::Events => self.render_event_levels(cx),
        };
        div()
            .id("roles-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .items_start()
                    .when(view.is_compact(), |this| this.flex_col())
                    .gap(px(COLUMN_GAP))
                    .pb(px(BOTTOM))
                    .child(self.render_role_list(roles, manage_names, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .max_w(px(DETAIL_WIDTH))
                            .mr(px(COLUMN_GAP))
                            .child(detail),
                    ),
            )
            .into_any_element()
    }

    fn render_role_list(
        &self,
        roles: &Roles,
        manage: bool,
        cx: &mut Context<ChatView>,
    ) -> impl IntoElement {
        let rows = role_options(Some(roles)).into_iter().map(|(level, name)| {
            let count = self.directory.level_count(level);
            let title = name.clone();
            role_row(
                ("role", level as usize),
                self.role_page.shown == Shown::Role(level),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::LABEL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child(group_digits(count)),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(panel) = panel(this) {
                    panel.role_page.show(Shown::Role(level), &title, window, cx);
                }
                cx.notify();
            }))
        });
        div()
            .flex_none()
            .w(px(LIST_WIDTH))
            .children(rows)
            .when(manage, |this| {
                this.child(
                    ui::button("create-role", "Create role", ButtonKind::Quiet)
                        .h(px(CREATE_HEIGHT))
                        .mt(px(CREATE_TOP))
                        .bg(rgb(theme::FIELD))
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(panel) = panel(this) {
                                panel.role_page.show(Shown::New, "", window, cx);
                                let focus = gpui::Focusable::focus_handle(
                                    panel.role_page.name.read(cx),
                                    cx,
                                );
                                window.focus(&focus, cx);
                            }
                            cx.notify();
                        })),
                )
            })
            .child(
                role_row(
                    "advanced-permissions",
                    self.role_page.shown == Shown::Events,
                )
                .mt(px(CREATE_TOP))
                .child("Advanced permissions")
                .on_click(cx.listener(|this, _, window, cx| {
                    if let Some(panel) = panel(this) {
                        panel.role_page.show(Shown::Events, "", window, cx);
                        let room_id = panel.room_id.clone();
                        this.client.server(ServerCommand::LoadEventLevels(room_id));
                    }
                    cx.notify();
                })),
            )
    }

    fn render_new_role(
        &self,
        roles: &Roles,
        manage: bool,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let page = &self.role_page;
        let name = page.name.read(cx).text().to_owned();
        let level = page.level.read(cx).text().to_owned();
        let valid = validate_role(&name, &level, &roles.custom);
        let problem = valid
            .as_ref()
            .err()
            .filter(|_| !name.trim().is_empty() && !level.trim().is_empty())
            .copied();
        div()
            .flex()
            .flex_col()
            .gap(px(FIELD_GAP))
            .child(form::field("Role name", &page.name))
            .child(
                div()
                    .w(px(LEVEL_WIDTH))
                    .child(form::field("Power level", &page.level)),
            )
            .child(form::help(problem.unwrap_or("A role can do everything that needs its power level or less. Moderators have 50, admins 100.")))
            .child(div().flex().child(form::button(
                "save-role",
                "Create role",
                true,
                manage && valid.is_ok(),
                Box::new(|this, window, cx| this.create_role(window, cx)),
                cx,
            )))
            .into_any_element()
    }

    fn render_role(
        &self,
        level: i64,
        roles: &Roles,
        manage: bool,
        manage_names: bool,
        view: &ChatView,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let custom = roles.custom.iter().position(|role| role.level == level);
        let editable = custom.filter(|_| manage_names && level < roles.own_level);
        let name = role_name(level, Some(roles));
        let typed = self.role_page.name.read(cx).text().trim().to_owned();
        let renamed = !typed.is_empty() && typed != name.as_ref();
        let spreads = if self.is_space() {
            self.space_wide.spreads()
        } else {
            roles
                .permissions
                .iter()
                .map(|(permission, level)| (*permission, Spread::Same(*level)))
                .collect()
        };
        let permissions = spreads
            .into_iter()
            .map(|(permission, spread)| {
                self.render_permission(permission, spread, level, roles, cx)
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap(px(FIELD_GAP))
            .child(match editable {
                Some(_) => form::field("Role name", &self.role_page.name),
                None => fixed_field("Role name", name).into_any_element(),
            })
            .when_some(editable, |this, index| {
                this.child(
                    div()
                        .flex()
                        .gap(px(CHIP_GAP))
                        .child(form::button(
                            "rename-role",
                            "Save name",
                            false,
                            renamed,
                            Box::new(move |this, _, cx| this.rename_role(index, cx)),
                            cx,
                        ))
                        .child(
                            ui::button("delete-role", "Delete role", ButtonKind::Danger).on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.delete_role(index, window, cx)
                                }),
                            ),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(FIELD_GAP))
                    .child(fixed_field("Power level", level.to_string().into()).w(px(LEVEL_WIDTH)))
                    .child(self.render_people(level, roles, manage, view, cx)),
            )
            .child(
                div()
                    .child(section_label().child("Permissions"))
                    .children(permissions),
            )
            .into_any_element()
    }

    fn render_permission(
        &self,
        permission: Permission,
        spread: Spread,
        level: i64,
        roles: &Roles,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let on = spread.allows(level);
        let needed = spread.highest();
        let next = if on {
            next_level(level, roles)
        } else {
            Some(level)
        };
        let next = next.filter(|next| roles.can_set_permission(needed, *next));
        let control = match next {
            None => form::label(if on { "Allowed" } else { "Not allowed" }),
            Some(level) => form::enable(
                ui::switch(("permission", permission as usize), on),
                !self.status.busy,
                Box::new(move |this, _, _| this.set_permission(permission, level)),
                cx,
            )
            .into_any_element(),
        };
        let (title, help) = permission_text(permission, self.is_space());
        div()
            .flex()
            .items_center()
            .gap(px(PERMISSION_GAP))
            .py(px(PERMISSION_PADDING))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_color(rgb(theme::TEXT_BRIGHT)).child(title))
                    .child(form::help(help))
                    .when(spread.is_mixed(), |this| {
                        this.child(form::help("Differs between rooms."))
                    }),
            )
            .child(div().flex_none().child(control))
            .into_any_element()
    }
}

pub(super) fn next_level(level: i64, roles: &Roles) -> Option<i64> {
    role_options(Some(roles))
        .into_iter()
        .map(|(option, _)| option)
        .filter(|option| *option > level)
        .min()
}

pub(super) fn role_row(id: impl Into<gpui::ElementId>, selected: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .cursor_pointer()
        .text_color(rgb(if selected {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_SECONDARY
        }))
        .when(selected, |this| this.bg(rgb(theme::SELECTED)))
        .when(!selected, |this| {
            this.hover(|style| style.bg(rgb(theme::FIELD)))
        })
}

pub(super) fn fixed_field(title: &'static str, value: SharedString) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(LABEL_GAP))
        .child(form::label(title))
        .child(
            div()
                .flex()
                .items_center()
                .h(px(FIELD_HEIGHT))
                .text_color(rgb(theme::TEXT))
                .child(value),
        )
}

impl ChatView {
    fn custom_roles(&mut self) -> Vec<CustomRole> {
        panel(self)
            .and_then(|panel| panel.roles.as_ref())
            .map(|roles| roles.custom.clone())
            .unwrap_or_default()
    }

    fn create_role(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut custom = self.custom_roles();
        let Some(panel) = panel(self) else {
            return;
        };
        let page = &mut panel.role_page;
        let Ok(role) = validate_role(
            page.name.read(cx).text(),
            page.level.read(cx).text(),
            &custom,
        ) else {
            return;
        };
        page.show(Shown::Role(role.level), &role.name, window, cx);
        custom.push(role);
        self.save_custom_roles(custom);
    }

    fn rename_role(&mut self, index: usize, cx: &mut Context<Self>) {
        let mut custom = self.custom_roles();
        let Some(panel) = panel(self) else {
            return;
        };
        let name = panel.role_page.name.read(cx).text().trim().to_owned();
        if let Some(role) = custom.get_mut(index) {
            role.name = name;
            self.save_custom_roles(custom);
        }
    }

    fn delete_role(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut custom = self.custom_roles();
        if index >= custom.len() {
            return;
        }
        custom.remove(index);
        if let Some(panel) = panel(self) {
            let admin = Role::Admin.level();
            panel.role_page.show(Shown::Role(admin), "", window, cx);
        }
        self.save_custom_roles(custom);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_a_permission_off_asks_for_the_next_role_up() {
        let roles = Roles {
            permissions: Vec::new(),
            custom: vec![CustomRole {
                name: "Helper".into(),
                level: 25,
            }],
            own_level: 100,
            change_levels: 100,
            kick: 50,
            ban: 50,
        };
        assert_eq!(next_level(0, &roles), Some(25));
        assert_eq!(next_level(25, &roles), Some(50));
        assert_eq!(next_level(50, &roles), Some(100));
        assert_eq!(next_level(100, &roles), None);
    }
}
