use std::{path::PathBuf, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, Entity, Focusable, KeyDownEvent, SharedString, Stateful,
    Subscription, Window, div, prelude::*, rgb,
};
use kith_core::{
    AccountCommand, Contact, EmailCommand, GifCommand, IdentityCommand, SecurityCommand,
};

use crate::{
    files,
    input::{Submitted, TextInput},
    theme,
    ui::{ButtonKind, button, dialog, dialog_layer, switch},
};

use super::{
    recovery_key::KeyPlace,
    view::{SettingsEvent, SettingsView},
};

const GAP: f32 = 8.0;
const KEY_FILE: &str = "kith-keys.txt";
const DIFFERENT: &str = "The two entries are not the same.";

#[derive(Clone, PartialEq)]
pub enum Ask {
    ChangePassword,
    AddEmail,
    AddPhone,
    PublishPhone(Contact),
    Deactivate,
    LogOutEverywhere,
    RenameSession { id: Arc<str>, name: SharedString },
    SignOutSession { id: Arc<str>, name: SharedString },
    ExportKeys,
    ImportKeys(PathBuf),
    BackupOff,
    DeleteGifs,
    UnlockMessages,
    ResetEncryption,
    AppPassword,
    RemoveAppPassword,
    LoginCode,
    Emails(Arc<str>),
}

pub struct Prompt {
    ask: Ask,
    inputs: Vec<Entity<TextInput>>,
    option: bool,
    error: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

struct Text {
    title: SharedString,
    hint: SharedString,
    accept: &'static str,
    danger: bool,
    option: Option<&'static str>,
}

impl Ask {
    fn repeats(&self) -> bool {
        matches!(
            self,
            Self::ChangePassword | Self::ExportKeys | Self::AppPassword
        )
    }

    fn opens_in_page(&self) -> bool {
        matches!(
            self,
            Self::AddEmail
                | Self::AddPhone
                | Self::PublishPhone(_)
                | Self::RenameSession { .. }
                | Self::UnlockMessages
        )
    }

    fn fields(&self) -> &'static [(&'static str, bool)] {
        match self {
            Self::ChangePassword => &[("New password", true), ("New password again", true)],
            Self::AddEmail => &[("Email address", false)],
            Self::AddPhone => &[("Country, like BE", false), ("Phone number", false)],
            Self::PublishPhone(_) => &[("Country, like BE", false)],
            Self::RenameSession { .. } => &[("Session name", false)],
            Self::AppPassword => &[("App password", true), ("App password again", true)],
            Self::ExportKeys => &[("Passphrase", true), ("Passphrase again", true)],
            Self::ImportKeys(_) => &[("Passphrase", true)],
            Self::UnlockMessages => &[("Recovery key", true)],
            Self::Deactivate
            | Self::LogOutEverywhere
            | Self::SignOutSession { .. }
            | Self::BackupOff
            | Self::DeleteGifs
            | Self::ResetEncryption
            | Self::RemoveAppPassword
            | Self::LoginCode
            | Self::Emails(_) => &[],
        }
    }

    fn text(&self) -> Text {
        let plain = |title: &'static str, hint, accept| Text {
            title: title.into(),
            hint: SharedString::new_static(hint),
            accept,
            danger: false,
            option: None,
        };
        let danger = |title: SharedString, hint, accept| Text {
            title,
            hint: SharedString::new_static(hint),
            accept,
            danger: true,
            option: None,
        };
        match self {
            Self::LoginCode => danger(
                "Show a login code?".into(),
                "Whoever has this code gets into your account. Only enter it in an app you trust, and never send it to anyone.",
                "Show the code",
            ),
            Self::Emails(address) => Text {
                title: "Get emails about missed messages?".into(),
                hint: format!("Your homeserver sends them to {address}. They contain names, room names and the text of messages, so your email provider can read them. Messages from encrypted rooms only show up as \"Encrypted message\".").into(),
                accept: "Turn on emails",
                danger: false,
                option: None,
            },
            Self::ChangePassword => Text {
                option: Some("Log out all other devices"),
                ..plain(
                    "Change your password",
                    "Your homeserver asks for the current one next.",
                    "Change password",
                )
            },
            Self::AddEmail => plain(
                "Add an email address",
                "Your homeserver sends a link to it. It helps you get back in when you forget your password.",
                "Add",
            ),
            Self::AddPhone => plain(
                "Add a phone number",
                "Your homeserver sends a code to it by text message. Use the two letter code of the country.",
                "Add",
            ),
            Self::PublishPhone(_) => plain(
                "Publish your phone number",
                "Your identity server gets the number itself and sends a code to it by text message. Use the two letter code of the country.",
                "Send the code",
            ),
            Self::Deactivate => Text {
                option: Some("Also hide my messages from people who join later"),
                ..danger(
                    "Deactivate your account?".into(),
                    "This can't be undone. You leave all rooms, and nobody can use this Matrix ID again.",
                    "Deactivate",
                )
            },
            Self::LogOutEverywhere => danger(
                "Log out everywhere?".into(),
                "All your devices are logged out, this one too. Make sure you have your recovery key, or you lose your encrypted messages.",
                "Log out everywhere",
            ),
            Self::RenameSession { .. } => plain(
                "Rename this session",
                "People you talk to can see session names, so leave private details out.",
                "Rename",
            ),
            Self::SignOutSession { name, .. } => danger(
                format!("Log out {name}?").into(),
                "That device needs to log in again to see your messages.",
                "Log out",
            ),
            Self::ExportKeys => plain(
                "Export your keys",
                "The file can decrypt your messages. The passphrase protects it, and you need it to import the file.",
                "Choose where to save",
            ),
            Self::ImportKeys(_) => plain(
                "Import keys",
                "Enter the passphrase the file was saved with.",
                "Import",
            ),
            Self::UnlockMessages => plain(
                "Unlock encrypted messages",
                "Enter the recovery key you saved when you set up encryption.",
                "Unlock",
            ),
            Self::DeleteGifs => danger(
                "Delete all GIFs?".into(),
                "This removes all favorites, tags and recent GIFs from every account on this computer and from your other devices. GIFs you uploaded stay on your homeserver, because Matrix can't delete media from a client.",
                "Delete all",
            ),
            Self::BackupOff => danger(
                "Turn off key backup?".into(),
                "The backup is deleted from your homeserver. New devices can't read your older messages without it.",
                "Turn off",
            ),
            Self::AppPassword => plain(
                "Choose an app password",
                "You enter it each time Kith starts. If you forget it, you have to log in again.",
                "Save",
            ),
            Self::RemoveAppPassword => danger(
                "Remove the app password?".into(),
                "Your login is then stored in a file that only your user can read, without encryption.",
                "Remove",
            ),
            Self::ResetEncryption => danger(
                "Reset encryption?".into(),
                "Only do this if you have no other device and no recovery key. Messages you can't read now stay unreadable for good, and people you talk to need to verify you again.",
                "Reset encryption",
            ),
        }
    }
}

impl SettingsView {
    pub(super) fn ask(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let inputs: Vec<Entity<TextInput>> = ask
            .fields()
            .iter()
            .map(|(placeholder, masked)| cx.new(|cx| TextInput::new(*placeholder, *masked, cx)))
            .collect();
        let subscriptions = inputs
            .iter()
            .map(|input| {
                cx.subscribe_in(input, window, |this, _, _: &Submitted, window, cx| {
                    this.submit_field(window, cx)
                })
            })
            .collect();
        if let (Ask::RenameSession { name, .. }, Some(input)) = (&ask, inputs.first()) {
            input.update(cx, |input, cx| input.set_text(name, window, cx));
        }
        if let Some(input) = inputs.first() {
            let focus = input.focus_handle(cx);
            window.focus(&focus, cx);
        }
        self.prompt = Some(Prompt {
            option: matches!(ask, Ask::ChangePassword),
            ask,
            inputs,
            error: None,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    pub(super) fn close_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let open = self.prompt.take().is_some();
        if open {
            let focus = self.focus_handle(cx);
            window.focus(&focus, cx);
            cx.notify();
        }
        open
    }

    fn submit_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let empty = self.prompt.as_ref().and_then(|prompt| {
            let input = prompt
                .inputs
                .iter()
                .find(|input| input.read(cx).text().is_empty())?;
            Some(input.focus_handle(cx)).filter(|focus| !focus.is_focused(window))
        });
        match empty {
            Some(focus) => window.focus(&focus, cx),
            None => self.accept_prompt(window, cx),
        }
    }

    fn next_field(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = &self.prompt else {
            return;
        };
        let focused = prompt
            .inputs
            .iter()
            .position(|input| input.focus_handle(cx).is_focused(window));
        if let Some(index) = focused {
            let next = &prompt.inputs[(index + 1) % prompt.inputs.len()];
            window.focus(&next.focus_handle(cx), cx);
        }
    }

    fn accept_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = &mut self.prompt else {
            return;
        };
        let values: Vec<String> = prompt
            .inputs
            .iter()
            .zip(prompt.ask.fields())
            .map(|(input, (_, masked))| {
                let text = input.read(cx).text();
                if *masked { text } else { text.trim() }.to_owned()
            })
            .collect();
        prompt.error = if values.iter().any(String::is_empty) {
            Some("Fill this in first.".into())
        } else if prompt.ask.repeats() && values[0] != values[1] {
            Some(DIFFERENT.into())
        } else {
            None
        };
        if prompt.error.is_some() {
            cx.notify();
            return;
        }
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        let focus = self.focus_handle(cx);
        window.focus(&focus, cx);
        self.run(prompt.ask, values, prompt.option, cx);
        cx.notify();
    }

    fn run(&mut self, ask: Ask, values: Vec<String>, option: bool, cx: &mut Context<Self>) {
        let mut values = values.into_iter();
        let value = values.next().unwrap_or_default();
        match ask {
            Ask::ChangePassword => self.client.account(AccountCommand::ChangePassword {
                current: None,
                new: value,
                log_out_devices: option,
            }),
            Ask::LoginCode => self.client.security(SecurityCommand::MakeLoginCode),
            Ask::Emails(address) => self.client.emails(EmailCommand::Set { address, on: true }),
            Ask::AddEmail => self.client.account(AccountCommand::AddEmail(value)),
            Ask::AddPhone => self.client.account(AccountCommand::AddPhone {
                country: value,
                number: values.next().unwrap_or_default(),
            }),
            Ask::PublishPhone(contact) => self.client.identity(IdentityCommand::PublishPhone {
                contact,
                country: value,
            }),
            Ask::Deactivate => self.client.account(AccountCommand::Deactivate {
                password: None,
                erase: option,
            }),
            Ask::LogOutEverywhere => {
                self.client.logout_everywhere();
                cx.emit(SettingsEvent::Close);
            }
            Ask::RenameSession { id, .. } => self.client.security(SecurityCommand::RenameDevice {
                device_id: id,
                name: value,
            }),
            Ask::SignOutSession { id, .. } => self.client.security(SecurityCommand::SignOut {
                device_id: id,
                password: None,
            }),
            Ask::ExportKeys => {
                let directory = dirs::document_dir().unwrap_or_else(|| PathBuf::from("."));
                files::save_as(&directory, KEY_FILE, cx, move |this, path| {
                    this.client.security(SecurityCommand::ExportKeys {
                        path,
                        passphrase: value,
                    })
                });
            }
            Ask::ImportKeys(path) => self.client.security(SecurityCommand::ImportKeys {
                path,
                passphrase: value,
            }),
            Ask::AppPassword => self.client.protect_storage(Some(value)),
            Ask::RemoveAppPassword => self.client.protect_storage(None),
            Ask::UnlockMessages => {
                self.status = Some("Unlocking encrypted messages".into());
                self.client.recover(value);
            }
            Ask::DeleteGifs => {
                self.client.gifs(GifCommand::DeleteAll);
                self.status = Some("Deleted all GIFs.".into());
            }
            Ask::BackupOff => self.client.security(SecurityCommand::SetKeyBackup(false)),
            Ask::ResetEncryption => {
                let command = SecurityCommand::ResetEncryption { password: None };
                self.make_key(KeyPlace::Advanced, command, cx);
            }
        }
    }

    pub(super) fn render_prompt_for(
        &self,
        ask: impl Fn(&Ask) -> bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prompt = self.prompt.as_ref().filter(|prompt| ask(&prompt.ask))?;
        let text = prompt.ask.text();
        let (note, color) = match &prompt.error {
            Some(error) => (error.clone(), theme::ERROR),
            None => (text.hint.clone(), theme::MUTED),
        };
        Some(
            div()
                .on_key_down(cx.listener(Self::tab_to_next_field))
                .flex()
                .flex_col()
                .gap(px(GAP))
                .pb(px(GAP))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .children(
                            prompt
                                .inputs
                                .iter()
                                .map(|input| div().flex_1().min_w_0().child(input.clone())),
                        )
                        .children(buttons(&text, cx)),
                )
                .child(
                    div()
                        .whitespace_normal()
                        .text_size(px(theme::LABEL_TEXT_SIZE))
                        .text_color(rgb(color))
                        .child(note),
                )
                .into_any_element(),
        )
    }

    fn tab_to_next_field(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "tab" {
            self.next_field(window, cx);
        }
    }

    pub(super) fn render_prompt(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let prompt = self
            .prompt
            .as_ref()
            .filter(|prompt| !prompt.ask.opens_in_page())?;
        let text = prompt.ask.text();
        let option = prompt.option;
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .children(prompt.inputs.iter().cloned())
            .children(text.option.map(|label| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP * 2.0))
                    .child(div().flex_1().min_w_0().child(label))
                    .child(switch("prompt-option", option).on_click(cx.listener(
                        move |this, _, _, cx| {
                            if let Some(prompt) = &mut this.prompt {
                                prompt.option = !option;
                            }
                            cx.notify();
                        },
                    )))
            }))
            .children(
                prompt
                    .error
                    .clone()
                    .map(|error| div().text_color(rgb(theme::ERROR)).child(error)),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .children(buttons(&text, cx)),
            )
            .into_any_element();
        Some(
            dialog_layer("prompt-backdrop")
                .on_key_down(cx.listener(Self::tab_to_next_field))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_prompt(window, cx);
                }))
                .child(dialog(text.title, text.hint, body))
                .into_any_element(),
        )
    }
}

fn buttons(text: &Text, cx: &mut Context<SettingsView>) -> [Stateful<Div>; 2] {
    let kind = if text.danger {
        ButtonKind::Danger
    } else {
        ButtonKind::Primary
    };
    [
        button("prompt-cancel", "Cancel", ButtonKind::Quiet).on_click(cx.listener(
            |this, _, window, cx| {
                this.close_prompt(window, cx);
            },
        )),
        button("prompt-accept", text.accept, kind)
            .on_click(cx.listener(|this, _, window, cx| this.accept_prompt(window, cx))),
    ]
}
