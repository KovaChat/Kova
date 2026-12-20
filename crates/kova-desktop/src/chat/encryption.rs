use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, ClipboardItem, Context, Entity, SharedString, Subscription, Window, div,
    prelude::*, rgb,
};
use kova_core::{RecoveryStatus, SecurityCommand, SecurityEvent};

use crate::{
    errors, icons,
    input::{Submitted, TextInput},
    theme,
    ui::{ButtonKind, button},
};

use super::{
    ChatView,
    dialog::{self, Status},
    menu::{Confirm, ConfirmAction},
};

const PADDING: f32 = 8.0;
const BANNER_ICON_SIZE: f32 = 18.0;

const UNVERIFIED: &str = "Your encrypted messages are locked on this device. Open Kova or another Matrix app on a device where you are already logged in, and confirm this one there. Lost every other device? Reset encryption as a last resort.";
const RESET_WARNING: &str = "Only do this if you have no other device and no recovery key. Messages you can't read now stay unreadable for good, and people you talk to need to verify you again.";

pub enum EncryptionDialog {
    Unlock {
        input: Entity<TextInput>,
        status: Status,
        _subscription: Subscription,
    },
    ShowKey(SharedString),
    Unverified,
}

impl ChatView {
    pub fn recovery(&self) -> RecoveryStatus {
        self.recovery
    }

    pub fn recovery_changed(
        &mut self,
        status: RecoveryStatus,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.recovery == RecoveryStatus::Enabled && status == RecoveryStatus::Incomplete {
            return;
        }
        self.recovery = status;
        if prompts_now(
            self.encryption_prompted,
            self.encryption_dialog.is_some(),
            status,
        ) {
            self.encryption_prompted = true;
            self.open_encryption(window, cx);
        }
        if status == RecoveryStatus::Enabled
            && matches!(
                self.encryption_dialog,
                Some(EncryptionDialog::Unlock { .. })
            )
        {
            self.encryption_dialog = None;
        }
        cx.notify();
    }

    pub fn recovered(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        match error {
            None => {
                self.recovery = RecoveryStatus::Enabled;
                if matches!(
                    self.encryption_dialog,
                    Some(EncryptionDialog::Unlock { .. })
                ) {
                    self.encryption_dialog = None;
                    self.refocus_composer = true;
                }
            }
            Some(message) => {
                if let Some(EncryptionDialog::Unlock { status, .. }) =
                    self.encryption_dialog.as_mut()
                {
                    *status = Status::Failed(
                        format!("That key didn't work. Check it and try again. ({message})").into(),
                    );
                }
            }
        }
        cx.notify();
    }

    pub fn recovery_key(&mut self, key: Arc<str>, cx: &mut Context<Self>) {
        self.encryption_dialog = Some(EncryptionDialog::ShowKey(key.into()));
        cx.notify();
    }

    pub fn security_event(
        &mut self,
        event: SecurityEvent,
        cx: &mut Context<Self>,
    ) -> Option<SharedString> {
        match event {
            SecurityEvent::Verification(verification) => {
                self.verification_changed(verification, cx)
            }
            SecurityEvent::Failed(error) => {
                let message = errors::sentence(&error);
                if !self.verification_failed(&message, cx) {
                    return Some(message);
                }
            }
            SecurityEvent::ScanFrame(frame) => self.scan_frame(&frame, cx),
            SecurityEvent::SavedKey(_)
            | SecurityEvent::SignedOut(_)
            | SecurityEvent::Devices(_)
            | SecurityEvent::Keys { .. }
            | SecurityEvent::QrLoginOffered(_)
            | SecurityEvent::LoginCode(_)
            | SecurityEvent::KeysExported
            | SecurityEvent::KeysImported { .. } => {}
        }
        None
    }

    pub fn open_encryption(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.recovery {
            RecoveryStatus::Disabled => self.client.enable_recovery(),
            RecoveryStatus::Unverified => {
                self.encryption_dialog = Some(EncryptionDialog::Unverified);
                cx.notify();
            }
            RecoveryStatus::Incomplete => {
                let input = cx.new(|cx| TextInput::new("Recovery key", true, cx));
                let subscription =
                    cx.subscribe_in(&input, window, |this, input, _: &Submitted, _, cx| {
                        let key = input.read(cx).text().to_string();
                        if let Some(EncryptionDialog::Unlock { status, .. }) =
                            this.encryption_dialog.as_mut()
                            && !key.trim().is_empty()
                            && !matches!(status, Status::Working(_))
                        {
                            *status = Status::Working("Unlocking encrypted messages".into());
                            this.client.recover(key);
                            cx.notify();
                        }
                    });
                let focus = gpui::Focusable::focus_handle(input.read(cx), cx);
                window.focus(&focus, cx);
                self.encryption_dialog = Some(EncryptionDialog::Unlock {
                    input,
                    status: Status::Idle,
                    _subscription: subscription,
                });
                cx.notify();
            }
            RecoveryStatus::Enabled | RecoveryStatus::Unfinished | RecoveryStatus::Unknown => {}
        }
    }

    fn verify_this_device(&mut self, cx: &mut Context<Self>) {
        self.encryption_dialog = None;
        self.client.security(SecurityCommand::VerifyOwnDevice(None));
        cx.notify();
    }

    pub fn close_dialogs(&mut self, cx: &mut Context<Self>) -> bool {
        if self.personal_question.take().is_some()
            || self.reason.take().is_some()
            || self.date.take().is_some()
            || self.confirm.take().is_some()
        {
            self.refocus_composer = self.server.dialog.is_none();
            cx.notify();
            return true;
        }
        if self.close_space_question() {
            cx.notify();
            return true;
        }
        let open = self.details.take().is_some()
            || self.encryption_dialog.take().is_some()
            || self.close_verification();
        if open {
            self.refocus_composer = true;
            cx.notify();
            return true;
        }
        if !self.server.covers_window() && self.close_page(cx) {
            return true;
        }
        if self.server.close() {
            self.refocus_composer = self.server.dialog.is_none();
            cx.notify();
            return true;
        }
        self.close_dock(cx)
    }

    fn ask_reset(&mut self, cx: &mut Context<Self>) {
        self.encryption_dialog = None;
        self.confirm = Some(Confirm {
            title: "Reset encryption?".into(),
            hint: RESET_WARNING,
            button: "Reset encryption",
            action: ConfirmAction::ResetEncryption,
        });
        cx.notify();
    }

    pub fn render_encryption_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (color, icon, text, action) = match self.recovery {
            RecoveryStatus::Incomplete => (
                theme::ERROR,
                icons::SHIELD_ALERT,
                "This device can't read your encrypted messages yet. Messages may look broken until you unlock them.",
                "Unlock messages",
            ),
            RecoveryStatus::Unverified => (
                theme::ERROR,
                icons::SHIELD_ALERT,
                "This device isn't verified, so it can't read your encrypted messages. Messages may look broken until you verify it.",
                "Verify this device",
            ),
            RecoveryStatus::Disabled => (
                theme::IDLE,
                icons::SHIELD_LOCK,
                "Recovery isn't set up. If you lose this device, you lose your encrypted messages.",
                "Set up recovery",
            ),
            RecoveryStatus::Enabled | RecoveryStatus::Unfinished | RecoveryStatus::Unknown => {
                return None;
            }
        };
        Some(
            div()
                .id("encryption-banner")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(PADDING * 1.5))
                .px(px(PADDING * 2.0))
                .py(px(PADDING))
                .bg(rgb(color))
                .text_color(rgb(theme::ON_ACCENT))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(BANNER_ICON_SIZE))
                        .child(icon),
                )
                .child(div().flex_1().min_w_0().whitespace_normal().child(text))
                .child(
                    div()
                        .id("encryption-banner-action")
                        .flex_none()
                        .px(px(PADDING * 1.5))
                        .py(px(PADDING / 2.0))
                        .rounded(px(theme::RADIUS))
                        .bg(rgb(theme::BACKGROUND))
                        .text_color(rgb(theme::TEXT_BRIGHT))
                        .cursor_pointer()
                        .tab_index(0)
                        .hover(|style| style.bg(rgb(theme::SELECTED)))
                        .focus_visible(|style| style.bg(rgb(theme::SELECTED)))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.open_encryption(window, cx)),
                        )
                        .child(action),
                )
                .into_any_element(),
        )
    }

    fn render_recovery_options(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(PADDING))
            .child(
                button(
                    "verify-device",
                    "Verify with another device",
                    ButtonKind::Primary,
                )
                .on_click(cx.listener(|this, _, _, cx| this.verify_this_device(cx))),
            )
            .child(
                button("reset-encryption", "Reset encryption", ButtonKind::Danger)
                    .on_click(cx.listener(|this, _, _, cx| this.ask_reset(cx))),
            )
            .into_any_element()
    }

    pub fn render_encryption_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        match self.encryption_dialog.as_ref()? {
            EncryptionDialog::Unlock { input, status, .. } => Some(dialog::render(
                "Unlock encrypted messages",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(PADDING * 2.0))
                    .child(dialog::with_status(input.clone().into_any_element(), status))
                    .child(div().text_color(rgb(theme::TEXT_SECONDARY)).child("Lost your key? You can also confirm this device from another device where you are logged in, or reset encryption as a last resort."))
                    .child(self.render_recovery_options(cx))
                    .into_any_element(),
                "Enter the recovery key you saved when you set up encryption, then press Enter."
                    .into(),
                cx,
            )),
            EncryptionDialog::Unverified => Some(dialog::render(
                "Verify this device",
                self.render_recovery_options(cx),
                UNVERIFIED.into(),
                cx,
            )),
            EncryptionDialog::ShowKey(key) => {
                let copied = key.clone();
                Some(dialog::render(
                    "Save your recovery key",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(PADDING))
                        .child(
                            div()
                                .w_full()
                                .whitespace_normal()
                                .p(px(PADDING))
                                .rounded(px(theme::RADIUS))
                                .bg(rgb(theme::FIELD))
                                .font_family(theme::CODE_FONT)
                                .text_color(rgb(theme::TEXT_BRIGHT))
                                .child(key.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(PADDING))
                                .child(
                                    button("copy-key", "Copy", ButtonKind::Plain)
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copied.to_string(),
                                        ))
                                    }),
                                )
                                .child(
                                    button("key-done", "Done", ButtonKind::Primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_dialogs(cx);
                                        })),
                                ),
                        )
                        .into_any_element(),
                    "You need this key to read encrypted messages on a new device. Keep it somewhere safe."
                        .into(),
                    cx,
                ))
            }
        }
    }
}

fn prompts_now(prompted: bool, dialog_open: bool, status: RecoveryStatus) -> bool {
    !prompted
        && !dialog_open
        && matches!(
            status,
            RecoveryStatus::Incomplete | RecoveryStatus::Unverified
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_encryption_prompt_opens_once_for_a_locked_device() {
        assert!(prompts_now(false, false, RecoveryStatus::Incomplete));
        assert!(prompts_now(false, false, RecoveryStatus::Unverified));
        assert!(!prompts_now(true, false, RecoveryStatus::Incomplete));
        assert!(!prompts_now(false, true, RecoveryStatus::Unverified));
        for settled in [
            RecoveryStatus::Enabled,
            RecoveryStatus::Disabled,
            RecoveryStatus::Unfinished,
            RecoveryStatus::Unknown,
        ] {
            assert!(!prompts_now(false, false, settled));
        }
    }
}
