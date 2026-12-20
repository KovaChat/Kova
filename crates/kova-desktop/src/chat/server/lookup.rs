use std::time::Duration;

use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, rgb};
use kova_core::{ExploreCommand, IdentityCommand, IdentityEvent, Person, phone_number};

use crate::{errors, theme};

use super::{super::ChatView, ServerDialog, form, invite::InviteDialog, suggestions::candidate};

const DEBOUNCE: Duration = Duration::from_millis(400);
const MIN_TERM: usize = 2;
const GAP: f32 = 8.0;

type Invite = Box<dyn Fn() -> IdentityCommand>;

#[derive(Default)]
pub struct Lookup {
    id: u64,
    identity: bool,
    note: Option<String>,
}

fn email(query: &str) -> Option<&str> {
    let query = query.trim();
    let (name, domain) = query.split_once('@')?;
    let valid = !name.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !query.contains([' ', ':', ',']);
    valid.then_some(query)
}

impl InviteDialog {
    pub fn is_contact(&self) -> bool {
        email(&self.query).is_some() || phone_number(&self.query).is_some()
    }

    pub fn render_contact(&self, cx: &mut Context<ChatView>) -> Option<AnyElement> {
        if let Some(note) = &self.lookup.note {
            return Some(form::help(note.clone()));
        }
        let room_id = self.room_id.clone();
        let (address, label, invite): (_, _, Invite) = if let Some(email) = email(&self.query) {
            let email = email.to_owned();
            let command = move || IdentityCommand::InviteEmail {
                room_id: room_id.clone(),
                email: email.clone(),
            };
            (
                self.query.trim().to_owned(),
                "Invite by email",
                Box::new(command),
            )
        } else {
            let phone = format!("+{}", phone_number(&self.query)?);
            let shown = phone.clone();
            let command = move || IdentityCommand::InvitePhone {
                room_id: room_id.clone(),
                phone: phone.clone(),
            };
            (shown, "Invite by phone", Box::new(command))
        };
        if !self.lookup.identity {
            return Some(form::help(
                "To invite someone by email address or phone number, set up an identity server first, under Being found in Settings.",
            ));
        }
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(format!(
                            "Your identity server gets {address} and sends the invite."
                        )),
                )
                .child(form::button(
                    "invite-contact",
                    label,
                    false,
                    true,
                    Box::new(move |this, _, _| this.client.identity(invite())),
                    cx,
                ))
                .into_any_element(),
        )
    }
}

impl ChatView {
    fn invite_dialog(&mut self) -> Option<&mut InviteDialog> {
        match &mut self.server.dialog {
            Some(ServerDialog::Invite(dialog)) => Some(dialog),
            _ => None,
        }
    }

    pub(super) fn look_up_people(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.invite_dialog() else {
            return;
        };
        dialog.lookup.id += 1;
        dialog.lookup.note = None;
        let (id, term) = (dialog.lookup.id, dialog.query.trim().to_owned());
        if term.chars().count() < MIN_TERM
            || email(&term).is_some()
            || phone_number(&term).is_some()
        {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |this, _| {
                if this
                    .invite_dialog()
                    .is_some_and(|dialog| dialog.lookup.id == id)
                {
                    this.client.explore(ExploreCommand::People { id, term });
                }
            });
        })
        .detach();
    }

    pub fn people_found(&mut self, id: u64, people: Vec<Person>, cx: &mut Context<Self>) {
        let nicknames = crate::people::map(cx);
        let (own, client) = (self.user_id.clone(), self.client.clone());
        let Some(dialog) = self.invite_dialog().filter(|dialog| dialog.lookup.id == id) else {
            return;
        };
        for person in people {
            let known = *person.user_id == *own
                || dialog
                    .candidates
                    .iter()
                    .any(|candidate| candidate.user_id == person.user_id);
            if !known {
                dialog.candidates.push(candidate(
                    &person.user_id,
                    &person.name,
                    person.avatar,
                    false,
                    &nicknames,
                ));
            }
        }
        dialog.refilter();
        dialog.check(&client);
        cx.notify();
    }

    pub fn identity_event(&mut self, event: &IdentityEvent, cx: &mut Context<Self>) {
        let Some(dialog) = self.invite_dialog() else {
            return;
        };
        match event {
            IdentityEvent::Server(server) => dialog.lookup.identity = server.accepted,
            IdentityEvent::EmailInvited { email, .. } => {
                dialog.lookup.note = Some(format!("Invited {email}."));
            }
            IdentityEvent::PhoneInvited { phone, .. } => {
                dialog.lookup.note = Some(format!("Invited {phone}."));
            }
            IdentityEvent::Failed(error) if !error.is_cancelled() => {
                dialog.status.error = Some(errors::sentence(error));
            }
            IdentityEvent::Published(_)
            | IdentityEvent::Unpublished(_)
            | IdentityEvent::Failed(_) => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_email_addresses_count() {
        assert_eq!(email(" bob@example.org "), Some("bob@example.org"));
        for text in [
            "bob",
            "@bob:example.org",
            "bob@example",
            "bob@.org",
            "a b@c.org",
        ] {
            assert_eq!(email(text), None, "{text}");
        }
    }
}
