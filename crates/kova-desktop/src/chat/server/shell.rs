use crate::zoom::px;
use gpui::{AnyElement, Context, Div, SharedString, Stateful, div, prelude::*, rgb};

use crate::{
    theme,
    ui::{
        PAGE_WIDTH, nav_divider, nav_group, nav_head, nav_row, page_back, page_close, page_content,
        page_nav,
    },
};

use super::{
    super::{ChatView, page::Form},
    ServerAction, ServerDialog, form,
    panel::{Section, ServerPanel, panel},
};

pub const CONTENT_WIDTH: f32 = PAGE_WIDTH;
const PICTURE_SIZE: f32 = 28.0;
const PICTURE_INSET: f32 = 22.0;
const PICTURE_GAP: f32 = 10.0;
const CONTENT_RIGHT: f32 = 88.0;

const ACCESS_SECTIONS: [(Section, &str); 5] = [
    (Section::Invites, "Invites"),
    (Section::Bans, "Banned people"),
    (Section::Addresses, "Addresses"),
    (Section::Homeservers, "Homeservers"),
    (Section::PolicyServer, "Policy server"),
];

impl ServerPanel {
    pub fn render(
        &self,
        view: &ChatView,
        form: Option<Form>,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let (title, description) = match &form {
            Some(form) => (form.title.clone(), form.hint.clone()),
            None => {
                let (title, description) = self.heading();
                (title.into(), description)
            }
        };
        let section = (form.is_none()).then_some(self.section);
        let description = div()
            .child(description)
            .children(form::error(self.status.error.as_ref()));
        let compact = view.is_compact();
        let back = compact.then(|| {
            page_back("server-back", "All settings").on_click(cx.listener(|this, _, _, cx| {
                if let Some(panel) = panel(this) {
                    panel.nav_open = true;
                }
                cx.notify();
            }))
        });
        div()
            .id("server-panel")
            .occlude()
            .absolute()
            .inset_0()
            .flex()
            .bg(rgb(theme::BACKGROUND))
            .when(!compact || self.nav_open, |this| {
                this.child(self.render_nav(view, cx))
            })
            .when(!compact || !self.nav_open, |this| {
                this.child(
                    page_content(title, description, back)
                        .when(
                            matches!(section, Some(Section::Overview | Section::Roles)),
                            |this| {
                                this.children(self.render_repair(cx))
                                    .children(self.render_allow_calls(cx))
                            },
                        )
                        .when(
                            matches!(section, Some(Section::Members | Section::Roles)),
                            |this| this.children(self.render_space_report(cx)),
                        )
                        .child(match form {
                            Some(form) => render_form(form),
                            None => self.render_page(view, cx),
                        }),
                )
            })
            .child(
                page_close("close-server-panel").on_click(cx.listener(|this, _, _, cx| {
                    this.close_dialogs(cx);
                })),
            )
            .children(self.directory.render_role_menu(self.roles.as_ref(), cx))
            .children(self.render_space_question(view, cx))
            .into_any_element()
    }

    fn render_page(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        match self.section {
            Section::Overview => self.render_overview(view, cx),
            Section::Roles => self.render_roles(view, cx),
            Section::Members => {
                self.directory
                    .render_members(self.roles.as_ref(), self.rights(view), cx)
            }
            Section::Rooms => self.render_rooms(view, cx),
            Section::Bans | Section::Invites => {
                self.directory
                    .render_moderation(self.section, self.rights(view), cx)
            }
            Section::Addresses => self.render_addresses(view, cx),
            Section::Homeservers => self.render_homeservers(view, cx),
            Section::PolicyServer => self.render_policy_server(view, cx),
            Section::Emoji => div()
                .flex_1()
                .min_h_0()
                .pr(px(CONTENT_RIGHT))
                .child(self.emoji.clone())
                .into_any_element(),
        }
    }

    fn heading(&self) -> (&'static str, SharedString) {
        let what = if self.is_space() { "space" } else { "room" };
        match self.section {
            Section::Overview => (
                "Overview",
                format!("The name, topic and image of this {what}, and who can join it.").into(),
            ),
            Section::Roles => (
                "Roles",
                format!(
                    "Roles set what people can do in this {what}. They map to Matrix power levels."
                )
                .into(),
            ),
            Section::Members => ("Members", self.directory.summary()),
            Section::Rooms => (
                "Rooms",
                "The rooms and categories people see in the sidebar, in this order.".into(),
            ),
            Section::Bans => (
                "Banned people",
                format!("They can't join this {what} until you unban them.").into(),
            ),
            Section::Invites => (
                "Invites",
                "People who were invited and have not answered yet.".into(),
            ),
            Section::Addresses => (
                "Addresses",
                format!("People use an address like #general:example.org to find this {what}.")
                    .into(),
            ),
            Section::Homeservers => (
                "Homeservers",
                format!("Which homeservers can take part in this {what}.").into(),
            ),
            Section::PolicyServer => (
                "Policy server",
                "It checks each new message for spam and abuse, so it sees every message of this room."
                    .into(),
            ),
            Section::Emoji => (
                "Emoji",
                format!("Emoji packs of this {what}. Everyone here can use them.").into(),
            ),
        }
    }

    fn render_nav(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let space = self.is_space();
        let mut sections = vec![
            (Section::Overview, "Overview"),
            (Section::Roles, "Roles"),
            (Section::Members, "Members"),
        ];
        if space {
            sections.push((Section::Rooms, "Rooms"));
        }
        if view.shows_section(Section::Emoji, cx) {
            sections.push((Section::Emoji, "Emoji"));
        }
        let access: Vec<_> = ACCESS_SECTIONS
            .into_iter()
            .filter(|(section, _)| view.shows_section(*section, cx))
            .collect();
        let leave = self.room_id.clone();
        let picture = self
            .overview
            .picture(&self.room_id, self.is_space())
            .map(|avatar| view.avatars.render(&avatar, PICTURE_SIZE));
        page_nav("server-nav", view.is_compact())
            .child(nav_head(self.title.clone()).map(|this| {
                match picture {
                    Some(picture) => div()
                        .flex()
                        .items_center()
                        .pl(px(PICTURE_INSET))
                        .child(picture)
                        .child(this.pl(px(PICTURE_GAP))),
                    None => this,
                }
            }))
            .child(nav_group(if space { "Space" } else { "Room" }))
            .children(
                sections
                    .into_iter()
                    .map(|(section, label)| self.render_nav_row(section, label, cx)),
            )
            .when(!access.is_empty(), |this| {
                this.child(nav_group("Access")).children(
                    access
                        .into_iter()
                        .map(|(section, label)| self.render_nav_row(section, label, cx)),
                )
            })
            .when(space, |this| {
                this.child(nav_divider()).child(
                    nav_row("leave-space", false)
                        .text_color(rgb(theme::ERROR))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let space_id = leave.clone();
                            this.server_action(ServerAction::LeaveServer { space_id }, window, cx)
                        }))
                        .child("Leave space"),
                )
            })
            .into_any_element()
    }

    fn render_nav_row(
        &self,
        section: Section,
        label: &'static str,
        cx: &mut Context<ChatView>,
    ) -> Stateful<Div> {
        nav_row(label, self.section == section)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !matches!(this.server.dialog, Some(ServerDialog::Panel(_))) {
                    this.server.close();
                }
                this.show_section(section);
                cx.notify();
            }))
            .child(label)
    }
}

fn render_form(form: Form) -> AnyElement {
    div()
        .id("server-form")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .w(px(CONTENT_WIDTH))
                .max_w_full()
                .pb(px(CONTENT_RIGHT))
                .child(form.body),
        )
        .into_any_element()
}
