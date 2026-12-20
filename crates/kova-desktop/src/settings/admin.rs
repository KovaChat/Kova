use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*};
use jiff::tz::TimeZone;
use kova_core::{AdminCommand, AdminConnection, AdminEvent, AdminUser};

use crate::{chat::format_time, errors};

use super::{
    controls::{Page, button, group, note, page, row, switch},
    pages::FIELD_WIDTH,
    view::SettingsView,
};

const GAP: f32 = 8.0;
const SHOWN_CONNECTIONS: usize = 10;
const SEEN_FORMAT: &str = "%-d %b %Y, %H:%M";

impl SettingsView {
    pub fn admin_event(&mut self, event: AdminEvent, cx: &mut Context<Self>) {
        match event {
            AdminEvent::Status(_) => {}
            AdminEvent::User(user) => {
                self.status = None;
                self.admin = Some(user);
            }
            AdminEvent::Failed(error) => self.status = Some(errors::sentence(&error)),
        }
        cx.notify();
    }

    pub(super) fn look_up_account(&mut self, cx: &mut Context<Self>) {
        let user = self.admin_user.read(cx).text().trim().to_owned();
        if !user.is_empty() {
            self.client.admin(AdminCommand::Load(user.into()));
        }
    }

    pub(super) fn render_homeserver(&self, cx: &mut Context<Self>) -> Page {
        let mut rows = vec![row(
            "Look up an account",
            "See where it was used last, and lock or suspend it.",
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(div().w(px(FIELD_WIDTH)).child(self.admin_user.clone()))
                .child(button(
                    "admin-load",
                    "Look up",
                    false,
                    Box::new(|this, _, _, cx| this.look_up_account(cx)),
                    cx,
                ))
                .into_any_element(),
        )];
        if let Some(user) = &self.admin {
            rows.extend(user_rows(user, cx));
        }
        page(
            "Homeserver",
            "Only admins of your homeserver see this page.",
            vec![group("Accounts", rows)],
        )
    }
}

fn user_rows(user: &AdminUser, cx: &mut Context<SettingsView>) -> Vec<AnyElement> {
    let mut rows = Vec::new();
    if let Some(locked) = user.locked {
        let user_id = user.user_id.clone();
        rows.push(row(
            format!("Lock {}", user.user_id),
            "They are shut out until you unlock the account. Nothing is deleted.",
            switch(
                "admin-lock",
                locked,
                move |this, _| {
                    this.client.admin(AdminCommand::SetLocked {
                        user_id: user_id.clone(),
                        locked: !locked,
                    })
                },
                cx,
            ),
        ));
    }
    if let Some(suspended) = user.suspended {
        let user_id = user.user_id.clone();
        rows.push(row(
            format!("Suspend {}", user.user_id),
            "They can still read, but not send messages or change anything.",
            switch(
                "admin-suspend",
                suspended,
                move |this, _| {
                    this.client.admin(AdminCommand::SetSuspended {
                        user_id: user_id.clone(),
                        suspended: !suspended,
                    })
                },
                cx,
            ),
        ));
    }
    if user.locked.is_none() && user.suspended.is_none() {
        rows.push(note("Your homeserver can't lock or suspend accounts."));
    }
    let zone = TimeZone::system();
    let connections: Vec<String> = user
        .connections
        .iter()
        .take(SHOWN_CONNECTIONS)
        .map(|connection| connection_line(connection, &zone))
        .collect();
    rows.push(row(
        format!("Last seen, {}", user.user_id),
        if connections.is_empty() {
            "Never".to_owned()
        } else {
            connections.join("\n")
        },
        div().into_any_element(),
    ));
    rows
}

fn connection_line(connection: &AdminConnection, zone: &TimeZone) -> String {
    let seen = connection
        .last_seen_ms
        .map(|seen| format_time(seen, SEEN_FORMAT, zone).to_string())
        .unwrap_or_else(|| "Time unknown".to_owned());
    let address = connection
        .ip
        .as_ref()
        .map(|ip| format!(" from {ip}"))
        .unwrap_or_default();
    format!("{seen}{address}")
}
