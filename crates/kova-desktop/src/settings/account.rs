use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*};
use kova_core::{AccountCommand, AccountDetails, AccountEvent, AccountPage, Contact, ContactKind};

use crate::login::support_lines;

use super::{
    controls::{Page, button, danger_button, group, note, page, row, switch},
    prompt::Ask,
    view::SettingsView,
};

const BUTTON_GAP: f32 = 8.0;

impl SettingsView {
    pub fn account_event(&mut self, event: AccountEvent, cx: &mut Context<Self>) {
        match event {
            AccountEvent::Details(details) => self.account = Some(details),
            AccountEvent::PasswordChanged => self.status = Some("Your password is changed.".into()),
            AccountEvent::Support(support) => self.support = support_lines(&support),
            AccountEvent::Failed(error) => self.status = Some(crate::errors::sentence(&error)),
        }
        cx.notify();
    }

    pub(super) fn render_account_page(&self, cx: &mut Context<Self>) -> Page {
        let mut groups = match &self.account {
            None => vec![note("Asking your homeserver what you can change.")],
            Some(details) => account_groups(self, details, cx),
        };
        if !self.support.is_empty() {
            groups.push(group(
                "Homeserver contacts",
                self.support.iter().cloned().map(note).collect(),
            ));
        }
        page(
            "Login and contact",
            "Your login, how to reach you, and who can invite you.",
            groups,
        )
    }
}

fn account_groups(
    view: &SettingsView,
    details: &AccountDetails,
    cx: &mut Context<SettingsView>,
) -> Vec<AnyElement> {
    let mut groups = vec![group("Login", login_rows(details, cx))];
    if !details.managed_in_browser {
        groups.push(group("Email and phone", contact_rows(view, details, cx)));
    }
    let blocked = details.invites_blocked;
    groups.push(group(
        "Invites",
        vec![row(
            "Block all invites",
            "Nobody can invite you to rooms or spaces, and your homeserver turns them away.",
            switch(
                "block-invites",
                blocked,
                move |this, _| {
                    this.client
                        .account(AccountCommand::SetInvitesBlocked(!blocked))
                },
                cx,
            ),
        )],
    ));
    let mut leaving = vec![row(
        "Log out everywhere",
        "Ends every session of this account, this one too.",
        ask_button(
            "log-out-everywhere",
            "Log out everywhere",
            Ask::LogOutEverywhere,
            cx,
        ),
    )];
    if details.managed_in_browser {
        leaving.push(row(
            "Deactivate account",
            "Your homeserver handles this on its own page.",
            page_button("deactivate-page", AccountPage::Deactivate, cx),
        ));
    } else if details.can_deactivate {
        leaving.push(row(
            "Deactivate account",
            "Closes your account for good.",
            ask_button("deactivate", "Deactivate", Ask::Deactivate, cx),
        ));
    }
    groups.push(group("Leaving", leaving));
    groups
}

fn login_rows(details: &AccountDetails, cx: &mut Context<SettingsView>) -> Vec<AnyElement> {
    if details.managed_in_browser {
        return vec![row(
            "Password and login",
            "Your homeserver handles these on its own page.",
            page_button("profile-page", AccountPage::Profile, cx),
        )];
    }
    if !details.can_change_password {
        return vec![note(
            "Your homeserver does not let you change the password.",
        )];
    }
    vec![row(
        "Password",
        "Changing it can log out your other devices.",
        button(
            "change-password",
            "Change password",
            false,
            Box::new(|this, _, window, cx| this.ask(Ask::ChangePassword, window, cx)),
            cx,
        ),
    )]
}

fn contact_rows(
    view: &SettingsView,
    details: &AccountDetails,
    cx: &mut Context<SettingsView>,
) -> Vec<AnyElement> {
    let mut rows: Vec<AnyElement> = details
        .contacts
        .iter()
        .enumerate()
        .map(|(index, contact)| contact_row(index, contact, details.can_change_contacts, cx))
        .collect();
    if rows.is_empty() {
        rows.push(note(
            "None yet. With an email address you can set a new password when you forget it.",
        ));
    }
    if let Some(form) =
        view.render_prompt_for(|ask| matches!(ask, Ask::AddEmail | Ask::AddPhone), cx)
    {
        rows.push(form);
    } else if details.can_change_contacts {
        let add = button(
            "add-email",
            "Add email address",
            false,
            Box::new(|this, _, window, cx| this.ask(Ask::AddEmail, window, cx)),
            cx,
        );
        let phone = button(
            "add-phone",
            "Add phone number",
            false,
            Box::new(|this, _, window, cx| this.ask(Ask::AddPhone, window, cx)),
            cx,
        );
        rows.push(
            div()
                .flex()
                .gap(px(BUTTON_GAP))
                .child(add)
                .child(phone)
                .into_any_element(),
        );
    }
    rows
}

fn contact_row(
    index: usize,
    contact: &Contact,
    removable: bool,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let kind = match contact.kind {
        ContactKind::Email => "Email",
        ContactKind::Phone => "Phone",
    };
    let address = SharedString::from(contact.address.to_string());
    if !removable {
        return row(address, kind, div().into_any_element());
    }
    let contact = contact.clone();
    row(
        address,
        kind,
        button(
            ("remove-contact", index),
            "Remove",
            false,
            Box::new(move |this, _, _, _| {
                this.client
                    .account(AccountCommand::RemoveContact(contact.clone()))
            }),
            cx,
        ),
    )
}

fn ask_button(
    id: &'static str,
    label: &'static str,
    ask: Ask,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    danger_button(
        id,
        label,
        Box::new(move |this, _, window, cx| this.ask(ask.clone(), window, cx)),
        cx,
    )
}

fn page_button(id: &'static str, page: AccountPage, cx: &mut Context<SettingsView>) -> AnyElement {
    button(
        id,
        "Open in browser",
        false,
        Box::new(move |this, _, _, _| this.client.account(AccountCommand::OpenPage(page))),
        cx,
    )
}
