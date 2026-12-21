use gpui::{ClipboardItem, Context, SharedString, Window, prelude::*};
use kova_core::{
    AccountEvent, AdminEvent, EmojiEvent, Error, Event, ExploreEvent, RoomEvent, SecurityCommand,
    SecurityEvent, VerificationStage, has_bridges,
};

use crate::{
    chat::ChatView,
    errors,
    login::{LoginView, UnlockView},
    people,
    settings::{Section, SettingsView},
};

use super::{Root, Screen};

const VERIFICATION_WAITS: &str = "Someone wants to verify. Close the settings to answer.";

impl Root {
    pub fn handle(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Accounts { accounts, active } => cx.set_global(people::Accounts {
                list: accounts.into(),
                active,
            }),
            Event::SessionEnded {
                user_id,
                can_log_in_again,
            } => {
                self.leave_account(cx);
                let client = self.client.clone();
                let homeserver = people::accounts(cx)
                    .list
                    .iter()
                    .find(|account| account.user_id == user_id)
                    .map(|account| account.homeserver.clone());
                self.screen = Screen::Login(cx.new(|cx| {
                    LoginView::session_ended(
                        client,
                        user_id,
                        can_log_in_again,
                        homeserver,
                        window,
                        cx,
                    )
                }));
            }
            Event::StorageLocked { wrong_password } => match &self.screen {
                Screen::Unlock(view) if wrong_password => {
                    view.update(cx, |view, cx| view.refused(window, cx));
                }
                _ => {
                    let client = self.client.clone();
                    self.screen = Screen::Unlock(cx.new(|cx| UnlockView::new(client, window, cx)));
                }
            },
            Event::StorageProtection(protection) => self.with_settings(cx, |settings, cx| {
                settings.protection = Some(protection);
                cx.notify();
            }),
            Event::LoginRequired if self.ended_notice(cx).is_some() => {}
            Event::LoginRequired | Event::LoggedOut => {
                self.leave_account(cx);
                let client = self.client.clone();
                self.screen = Screen::Login(cx.new(|cx| LoginView::new(client, window, cx)));
            }
            Event::LoggedIn { user_id } => {
                people::set_homeserver_admin(false, cx);
                self.release_chats(cx);
                self.qr = None;
                if let Some(notice) = self.ended_notice(cx) {
                    self.toasts.error(notice, cx);
                }
                let connects = match &self.screen {
                    Screen::Login(login) => {
                        login.read(cx).creates_account() && has_bridges(&user_id)
                    }
                    _ => false,
                };
                let client = self.client.clone();
                let chat = cx.new(|cx| ChatView::new(client, user_id, window, cx));
                self.screen = Screen::Chat(chat);
                if connects {
                    self.open_settings(Some(Section::Bridges), window, cx);
                }
            }
            Event::LoginMethods(methods) => {
                self.with_login(cx, |login, cx| login.discovered(methods, window, cx));
            }
            Event::PasswordReset(Ok(())) => {
                self.with_login(cx, |login, cx| login.password_reset(window, cx));
            }
            Event::PasswordReset(Err(error)) | Event::LoginFailed(error) => {
                self.qr = None;
                self.with_login(cx, |login, cx| login.failed(errors::sentence(&error), cx));
            }
            Event::LoginIcon {
                key,
                bytes: Some(bytes),
            } => self.with_login(cx, |login, cx| login.icon_loaded(key, &bytes, cx)),
            Event::DeviceLogin {
                code,
                url,
                full_url,
            } => self.with_login(cx, |login, cx| login.device_code(code, url, full_url, cx)),
            Event::Auth(prompt) => self.ask_auth(prompt, window, cx),
            Event::Connection(connection) => self.connection_changed(connection, cx),
            Event::Account(event) => self.account_event(event, cx),
            Event::Admin(AdminEvent::Status(admin)) => people::set_homeserver_admin(admin, cx),
            Event::Admin(event) => {
                self.with_settings(cx, |settings, cx| settings.admin_event(event, cx))
            }
            Event::Identity(event) => {
                if let Screen::Chat(chat) = &self.screen {
                    chat.update(cx, |chat, cx| chat.identity_event(&event, cx));
                }
                self.with_settings(cx, |settings, cx| settings.identity_event(event, cx))
            }
            Event::Emails(event) => {
                self.with_settings(cx, |settings, cx| settings.email_event(event, cx))
            }
            Event::Bridges(event) => {
                self.with_settings(cx, |settings, cx| settings.bridge_event(event, cx))
            }
            Event::Explore(ExploreEvent::Ignored(people)) => {
                self.with_settings(cx, |settings, cx| {
                    settings.ignored = people;
                    cx.notify();
                })
            }
            Event::Working(work) => {
                self.title_bar
                    .update(cx, |bar, cx| bar.set_working(work, cx));
            }
            Event::Security(event) => self.security_event(event, cx),
            Event::QrLogin(event) => self.qr_login_event(event, window, cx),
            Event::IncomingCall(call) => {
                self.incoming.clone_from(&call);
                self.with_call(cx, |view, cx| view.set_incoming(call, cx));
            }
            Event::CallDeclined { user_id, name } => {
                let name = people::name(&user_id, &name, cx);
                self.toasts.info(format!("{name} declined the call."), cx);
            }
            Event::Emoji(event) => {
                let new_packs = matches!(event, EmojiEvent::Packs { .. });
                crate::emoji::handle(event, Some(window), cx);
                if new_packs && let Screen::Chat(chat) = &self.screen {
                    chat.update(cx, |chat, cx| chat.refresh_emoji(cx));
                }
            }
            Event::Profiles(event) => crate::profile::handle(event, Some(window), cx),
            Event::Room(RoomEvent::Failed(error)) | Event::Failed(error) => self.failed(&error, cx),
            Event::Room(RoomEvent::Reported) => self
                .toasts
                .info("Thanks. The admins of your homeserver got your report.", cx),
            Event::Room(RoomEvent::Link(url)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(url.to_string()));
                self.toasts.info("Link copied.", cx)
            }
            Event::Joined {
                ref room_id,
                address: Some(ref address),
            } if self.settings.as_ref().is_some_and(|settings| {
                settings.update(cx, |settings, _| {
                    settings.takes_joined_list(address, room_id)
                })
            }) => {}
            event => self.chat_event(event, window, cx),
        }
        cx.notify();
    }

    pub(super) fn failed(&mut self, error: &Error, cx: &mut Context<Self>) {
        let offline = match &self.screen {
            Screen::Chat(chat) => !chat.read(cx).is_online(),
            _ => false,
        };
        if !error.is_cancelled() && !(offline && error.waits_for_connection()) {
            self.toasts.error(errors::sentence(error), cx);
        }
    }

    pub(super) fn with_login(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut LoginView, &mut Context<LoginView>),
    ) {
        if let Screen::Login(login) = &self.screen {
            login.update(cx, change);
        }
    }

    pub(super) fn with_settings(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut SettingsView, &mut Context<SettingsView>),
    ) {
        if let Some(settings) = &self.settings {
            settings.update(cx, change);
        }
    }

    fn settings_notice(&mut self, message: SharedString, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            self.with_settings(cx, |settings, cx| {
                settings.status = Some(message);
                cx.notify();
            });
        } else {
            self.toasts.info(message, cx);
        }
    }

    fn account_event(&mut self, event: AccountEvent, cx: &mut Context<Self>) {
        match event {
            AccountEvent::Failed(error) if error.is_cancelled() => {}
            AccountEvent::Failed(_) if self.locked.is_some() => {}
            AccountEvent::Support(support) if let Some(locked) = &self.locked => {
                locked.update(cx, |locked, cx| locked.support_loaded(support, cx));
            }
            event => self.with_settings(cx, |settings, cx| settings.account_event(event, cx)),
        }
    }

    fn security_event(&mut self, event: SecurityEvent, cx: &mut Context<Self>) {
        if self.settings.is_some()
            && let SecurityEvent::Verification(verification) = &event
            && matches!(verification.stage, VerificationStage::Incoming { .. })
        {
            self.toasts.info(VERIFICATION_WAITS, cx);
        }
        if matches!(event, SecurityEvent::Failed(_)) {
            self.with_settings(cx, SettingsView::security_failed);
        }
        match event {
            SecurityEvent::Failed(error) if error.is_cancelled() => {}
            SecurityEvent::Devices(devices) => {
                self.with_settings(cx, |settings, cx| settings.set_devices(devices, cx));
            }
            SecurityEvent::Keys {
                saved,
                backup,
                verified_only,
            } => {
                self.with_settings(cx, |settings, cx| {
                    settings.set_keys(saved, backup, verified_only, cx)
                });
            }
            SecurityEvent::LoginCode(code) => {
                self.with_settings(cx, |settings, cx| settings.show_login_code(&code, cx));
            }
            SecurityEvent::QrLoginOffered(offered) => {
                self.with_settings(cx, |settings, cx| {
                    settings.qr_login_offered = offered;
                    cx.notify();
                });
            }
            SecurityEvent::KeysExported => self.settings_notice(
                "Your keys are saved. Keep the file and its passphrase safe.".into(),
                cx,
            ),
            SecurityEvent::KeysImported { imported, total } => {
                let message: SharedString = match (imported, total) {
                    (_, 0) => "The file has no keys in it.".into(),
                    (0, _) => "You already had all the keys in this file.".into(),
                    _ => format!("Imported {imported} of {total} keys.").into(),
                };
                self.settings_notice(message, cx)
            }
            SecurityEvent::SavedKey(key) if self.settings.is_some() => {
                self.with_settings(cx, |settings, cx| settings.saved_key(key, cx));
            }
            SecurityEvent::SignedOut(_) => self.client.security(SecurityCommand::LoadDevices),
            event => {
                if let Screen::Chat(chat) = &self.screen
                    && let Some(error) = chat.update(cx, |chat, cx| chat.security_event(event, cx))
                {
                    self.toasts.error(error, cx);
                }
            }
        }
    }
}
