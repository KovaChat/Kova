use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, rgb};
use kova_core::{Contact, ContactKind, IdentityCommand, IdentityEvent, IdentityServer};

use crate::{errors, theme};

use super::{
    controls::{Page, button, danger_button, group, note, page, row},
    pages::FIELD_WIDTH,
    prompt::Ask,
    view::SettingsView,
};

const GAP: f32 = 8.0;
const PURPOSE: &str = "An identity server lets people who know your email address or phone number find your Matrix ID.";
const NONE_YET: &str = "Kova uses none until you enter one here.";
const SENT_ITSELF: &str = "Publishing sends the email address or phone number itself to the identity server. Taking it back removes it there.";
const SHARED: &str = "If you agree, Kova logs in there with your Matrix ID. An email address or phone number is only sent when you publish it, or when you invite someone with it.";

fn shown(contact: &Contact) -> String {
    match contact.kind {
        ContactKind::Email => contact.address.to_string(),
        ContactKind::Phone => format!("+{}", contact.address.trim_start_matches('+')),
    }
}

impl SettingsView {
    pub fn identity_event(&mut self, event: IdentityEvent, cx: &mut Context<Self>) {
        self.status = match event {
            IdentityEvent::Server(server) => {
                self.identity = Some(server);
                None
            }
            IdentityEvent::Published(contact) => {
                Some(format!("People can find you with {} now.", shown(&contact)).into())
            }
            IdentityEvent::Unpublished(contact) => {
                Some(format!("{} is no longer on the identity server.", shown(&contact)).into())
            }
            IdentityEvent::EmailInvited { .. } | IdentityEvent::PhoneInvited { .. } => None,
            IdentityEvent::Failed(error) if error.is_cancelled() => None,
            IdentityEvent::Failed(error) => Some(errors::sentence(&error)),
        };
        cx.notify();
    }

    pub(super) fn render_identity(&self, cx: &mut Context<Self>) -> Page {
        let mut groups = Vec::new();
        match &self.identity {
            None => {}
            Some(IdentityServer { address: None, .. }) => {
                groups.push(group(
                    "Identity server",
                    vec![self.enter_row(cx), note(NONE_YET)],
                ));
            }
            Some(server) if !server.accepted => groups.push(terms(server, cx)),
            Some(server) => {
                groups.push(group("Identity server", vec![connected(server, cx)]));
                groups.push(group("Your contacts", self.contact_rows(cx)));
            }
        }
        page("Being found", PURPOSE, groups)
    }

    pub(super) fn enter_identity_server(&mut self, cx: &mut Context<Self>) {
        let address = self.identity_server.read(cx).text().trim().to_owned();
        if !address.is_empty() {
            self.client.identity(IdentityCommand::Enter(address));
        }
    }

    fn enter_row(&self, cx: &mut Context<Self>) -> AnyElement {
        row(
            "Address",
            "Kova only reads its terms first. Nothing about you is sent.",
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(div().w(px(FIELD_WIDTH)).child(self.identity_server.clone()))
                .child(button(
                    "enter-identity",
                    "Read the terms",
                    false,
                    Box::new(|this, _, _, cx| this.enter_identity_server(cx)),
                    cx,
                ))
                .into_any_element(),
        )
    }

    fn contact_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let contacts: &[Contact] = self
            .account
            .as_ref()
            .map_or(&[], |account| account.contacts.as_slice());
        if contacts.is_empty() {
            return vec![note(
                "Your account has no email address or phone number yet. Add one under Login and contact.",
            )];
        }
        let rows = contacts.iter().enumerate().map(|(index, contact)| {
            let (publish, take_back) = (contact.clone(), contact.clone());
            let form = self.render_prompt_for(
                |ask| matches!(ask, Ask::PublishPhone(asked) if asked == contact),
                cx,
            );
            let row = row(
                shown(contact),
                "",
                div()
                    .flex()
                    .gap(px(GAP))
                    .child(button(
                        ("publish", index),
                        "Publish",
                        false,
                        Box::new(move |this, _, window, cx| match publish.kind {
                            ContactKind::Email => this
                                .client
                                .identity(IdentityCommand::Publish(publish.clone())),
                            ContactKind::Phone => {
                                this.ask(Ask::PublishPhone(publish.clone()), window, cx)
                            }
                        }),
                        cx,
                    ))
                    .child(button(
                        ("take-back", index),
                        "Take back",
                        false,
                        Box::new(move |this, _, _, _| {
                            this.client
                                .identity(IdentityCommand::Unpublish(take_back.clone()))
                        }),
                        cx,
                    ))
                    .into_any_element(),
            );
            div()
                .flex()
                .flex_col()
                .child(row)
                .children(form)
                .into_any_element()
        });
        std::iter::once(note(SENT_ITSELF)).chain(rows).collect()
    }
}

fn terms(server: &IdentityServer, cx: &mut Context<SettingsView>) -> AnyElement {
    let address = server.address.as_deref().unwrap_or_default();
    let mut rows = vec![note(SHARED)];
    rows.extend(server.policies.iter().enumerate().map(|(index, policy)| {
        let url = policy.url.to_string();
        div()
            .id(("identity-policy", index))
            .text_color(rgb(theme::TEXT))
            .underline()
            .cursor_pointer()
            .on_click(move |_, _, cx| cx.open_url(&url))
            .child(policy.name.to_string())
            .into_any_element()
    }));
    let question = if server.policies.is_empty() {
        "This server has no terms to read."
    } else {
        "Read the documents above first."
    };
    rows.push(row(
        format!("Use {address}?"),
        question,
        div()
            .flex()
            .gap(px(GAP))
            .child(button(
                "refuse-identity",
                "No",
                false,
                Box::new(|this, _, _, _| this.client.identity(IdentityCommand::Disconnect)),
                cx,
            ))
            .child(button(
                "accept-identity",
                if server.policies.is_empty() {
                    "Use it"
                } else {
                    "I agree"
                },
                true,
                Box::new(|this, _, _, _| this.client.identity(IdentityCommand::Accept)),
                cx,
            ))
            .into_any_element(),
    ));
    group("Terms", rows)
}

fn connected(server: &IdentityServer, cx: &mut Context<SettingsView>) -> AnyElement {
    row(
        server.address.as_deref().unwrap_or_default().to_owned(),
        "Take back what you published before you disconnect. It stays there otherwise.",
        danger_button(
            "disconnect-identity",
            "Disconnect",
            Box::new(|this, _, _, _| this.client.identity(IdentityCommand::Disconnect)),
            cx,
        ),
    )
}
