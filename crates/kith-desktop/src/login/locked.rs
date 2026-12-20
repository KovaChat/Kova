use std::rc::Rc;

use crate::zoom::px;
use gpui::{Context, FontWeight, SharedString, Window, div, prelude::*, rgb};
use kith_core::{AccountCommand, Client, ServerSupport, one_line};

use crate::{
    logo, theme,
    ui::{ButtonKind, button, section_label},
};

const WEB_PREFIX: &str = "https://";
const WIDTH: f32 = 420.0;
const GAP: f32 = 16.0;
const LINE_GAP: f32 = 4.0;
const MARK_SIZE: f32 = 48.0;

pub struct LockedView {
    client: Rc<Client>,
    support: Option<ServerSupport>,
}

impl LockedView {
    pub fn new(client: Rc<Client>) -> Self {
        client.account(AccountCommand::LoadSupport);
        Self {
            client,
            support: None,
        }
    }

    pub fn support_loaded(&mut self, support: ServerSupport, cx: &mut Context<Self>) {
        self.support = Some(support);
        cx.notify();
    }
}

pub fn support_lines(support: &ServerSupport) -> Vec<SharedString> {
    let mut lines: Vec<String> = support
        .contacts
        .iter()
        .filter_map(|contact| {
            let address = contact.matrix_id.as_ref().or(contact.email.as_ref())?;
            let role = match contact.role.rsplit('.').next() {
                Some("admin") => "Admin",
                Some("security") => "Security",
                _ => "Contact",
            };
            Some(format!("{role}: {address}"))
        })
        .collect();
    lines.extend(support.page.as_ref().map(|page| page.to_string()));
    lines.iter().map(|line| one_line(line).into()).collect()
}

impl Render for LockedView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = self.support.as_ref().map(support_lines).unwrap_or_default();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(GAP))
                    .w(px(WIDTH))
                    .max_w_full()
                    .child(logo::mark(MARK_SIZE))
                    .child(
                        div()
                            .text_size(px(theme::PAGE_TITLE_TEXT_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_BRIGHT))
                            .child("This account is locked"),
                    )
                    .child(
                        div()
                            .whitespace_normal()
                            .text_color(rgb(theme::MUTED))
                            .child("The admin of your homeserver locked it. Ask them why, and how to get it back. Kith checks again by itself."),
                    )
                    .when(!lines.is_empty(), |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(LINE_GAP))
                                .child(section_label().child("Homeserver contacts"))
                                .children(lines.into_iter().enumerate().map(|(index, line)| {
                                    let url = line.clone();
                                    div()
                                        .id(("support-line", index))
                                        .truncate()
                                        .when(line.starts_with(WEB_PREFIX), |this| {
                                            this.underline()
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| cx.open_url(&url))
                                        })
                                        .child(line)
                                })),
                        )
                    })
                    .child(
                        button("locked-log-out", "Log out", ButtonKind::Danger)
                            .on_click(cx.listener(|this, _, _, _| this.client.logout())),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use kith_core::ServerContact;

    use super::*;

    #[test]
    fn contacts_prefer_a_matrix_id_and_name_the_role() {
        let support = ServerSupport {
            contacts: vec![ServerContact {
                role: "m.role.admin".into(),
                matrix_id: Some("@admin:example.org".into()),
                email: Some("admin@example.org".into()),
            }],
            page: Some("https://example.org/help".into()),
        };
        assert_eq!(
            support_lines(&support),
            ["Admin: @admin:example.org", "https://example.org/help"]
        );
    }
}
