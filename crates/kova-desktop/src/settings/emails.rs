use std::sync::Arc;

use gpui::{AnyElement, Context, prelude::*};
use kova_core::{EmailAddress, EmailCommand, EmailEvent};

use crate::{
    errors,
    ui::{radio_row, switch},
};

use super::{
    controls::{block, button, group, note, row},
    prompt::Ask,
    view::{Section, SettingsView},
};

const TITLE: &str = "Email me about messages I missed";

#[derive(Default)]
pub(super) struct Emails {
    addresses: Option<Vec<EmailAddress>>,
    chosen: Option<Arc<str>>,
}

impl Emails {
    fn current(&self) -> Option<&EmailAddress> {
        let addresses = self.addresses.as_ref()?;
        addresses
            .iter()
            .find(|email| email.on)
            .or_else(|| {
                addresses
                    .iter()
                    .find(|email| Some(&email.address) == self.chosen.as_ref())
            })
            .or_else(|| addresses.first())
    }
}

impl SettingsView {
    pub fn email_event(&mut self, event: EmailEvent, cx: &mut Context<Self>) {
        match event {
            EmailEvent::Addresses(addresses) => self.emails.addresses = Some(addresses),
            EmailEvent::Failed(error) => self.status = Some(errors::sentence(&error)),
        }
        cx.notify();
    }

    pub(super) fn render_emails(&self, cx: &mut Context<Self>) -> AnyElement {
        group("Emails", self.email_rows(cx))
    }

    fn email_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(addresses) = &self.emails.addresses else {
            return vec![note("Loading your email addresses")];
        };
        let Some(current) = self.emails.current() else {
            return vec![row(
                TITLE,
                "Add an email address to your account first.",
                button(
                    "emails-add-address",
                    "Add email address",
                    false,
                    Box::new(|this, _, window, cx| {
                        this.select(Section::Account, cx);
                        this.ask(Ask::AddEmail, window, cx);
                    }),
                    cx,
                ),
            )];
        };
        let (on, address) = (current.on, current.address.clone());
        let hint = format!("Your homeserver sends them to {address}.");
        let toggle = switch("emails", on).on_click(cx.listener(move |this, _, window, cx| {
            let address = address.clone();
            if on {
                this.client.emails(EmailCommand::Set { address, on: false });
            } else {
                this.ask(Ask::Emails(address), window, cx);
            }
        }));
        let mut rows = vec![row(TITLE, hint, toggle.into_any_element())];
        if addresses.len() > 1 && !on {
            let chosen = &current.address;
            let choices = addresses.iter().enumerate().map(|(index, email)| {
                let address = email.address.clone();
                radio_row(
                    ("email-address", index),
                    address.to_string(),
                    address == *chosen,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.emails.chosen = Some(address.clone());
                    cx.notify();
                }))
                .into_any_element()
            });
            rows.push(block(choices.collect()));
        }
        rows
    }
}
