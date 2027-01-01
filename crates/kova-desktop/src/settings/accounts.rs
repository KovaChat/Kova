use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, rgb};
use kova_core::StorageProtection;

use crate::{avatar::Avatar, people, profile::ProfileStore, theme, ui};

use super::{
    controls::{Page, button, danger_button, group, page, row},
    prompt::Ask,
    view::{SettingsEvent, SettingsView},
};

#[cfg(not(target_family = "wasm"))]
const APP_PASSWORD: &str = "Your system has no keyring, so your login is stored in a file that only your user can read. An app password encrypts it.";
#[cfg(target_family = "wasm")]
const APP_PASSWORD: &str = "Your login is stored in this browser, where a browser extension or someone else who uses it could read it. An app password encrypts it.";

const GAP: f32 = 8.0;
const ACCOUNT_AVATAR: f32 = 28.0;

impl SettingsView {
    pub(super) fn render_accounts(&self, cx: &mut Context<Self>) -> Page {
        let accounts = people::accounts(cx);
        let rows: Vec<AnyElement> = accounts
            .list
            .iter()
            .enumerate()
            .map(|(index, account)| {
                let active = accounts.active.as_deref() == Some(&*account.id);
                let id = account.id.clone();
                let control = if active {
                    danger_button(
                        ("log-out", index),
                        "Log out",
                        Box::new(|this, _, _, cx| {
                            this.client.logout();
                            cx.emit(SettingsEvent::Close);
                        }),
                        cx,
                    )
                } else {
                    button(
                        ("switch", index),
                        "Switch",
                        false,
                        Box::new(move |this, _, _, cx| {
                            this.client.switch_account(id.clone());
                            cx.emit(SettingsEvent::Close);
                        }),
                        cx,
                    )
                };
                let store = cx.global::<ProfileStore>();
                let own = store
                    .own()
                    .filter(|own| own.user_id == account.user_id && active);
                let name: SharedString = own
                    .and_then(|own| own.name.clone())
                    .or_else(|| account.name.clone())
                    .map_or_else(|| account.user_id.clone().into(), SharedString::from);
                let avatar = Avatar::new(
                    &account.user_id,
                    own.map_or_else(|| account.avatar.clone(), |own| own.avatar.clone()),
                );
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP * 1.5))
                    .py(px(GAP))
                    .child(store.avatars().render(&avatar, ACCOUNT_AVATAR))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(GAP))
                                    .child(
                                        div()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::TEXT))
                                            .child(name),
                                    )
                                    .when(active, |this| {
                                        this.child(
                                            div()
                                                .flex_none()
                                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                                .text_color(rgb(theme::MUTED))
                                                .child("Current"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::SMALL_TEXT_SIZE))
                                    .text_color(rgb(theme::MUTED))
                                    .child(format!(
                                        "{} on {}",
                                        account.user_id, account.homeserver
                                    )),
                            ),
                    )
                    .child(control)
                    .into_any_element()
            })
            .collect();
        let mut content = vec![
            group("Logged in", rows),
            group(
                "Add another",
                vec![row(
                    "Add an account",
                    "Log in to another Matrix account, on any homeserver.",
                    button(
                        "add-account",
                        "Add",
                        false,
                        Box::new(|_, _, _, cx| cx.emit(SettingsEvent::AddAccount)),
                        cx,
                    ),
                )],
            ),
        ];
        content.extend(self.render_app_password(cx));
        page(
            "Accounts",
            "The Matrix accounts logged in on this computer. Switching keeps every account logged in.",
            content,
        )
    }

    fn render_app_password(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let on = match self.protection? {
            StorageProtection::Keyring => return None,
            StorageProtection::Password => true,
            StorageProtection::None => false,
        };
        let ask = move |view: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            let ask = if on {
                Ask::RemoveAppPassword
            } else {
                Ask::AppPassword
            };
            view.ask(ask, window, cx);
        };
        let mut rows = vec![row(
            "Ask for a password when Kova starts",
            APP_PASSWORD,
            ui::switch("app-password", on)
                .on_click(cx.listener(move |this, _, window, cx| ask(this, window, cx)))
                .into_any_element(),
        )];
        if on {
            rows.push(row(
                "Change the app password",
                "The new one counts from the next start.",
                button(
                    "change-app-password",
                    "Change",
                    false,
                    Box::new(|this, _, window, cx| this.ask(Ask::AppPassword, window, cx)),
                    cx,
                ),
            ));
        }
        Some(group("App password", rows))
    }
}
