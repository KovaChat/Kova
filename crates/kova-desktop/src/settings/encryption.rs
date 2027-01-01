use gpui::{Context, Window};
use kova_core::{RecoveryStatus, SecurityCommand};

use crate::{files, icons};

use super::{
    controls::{Page, button, danger_button, group, note, page, row, status, switch},
    prompt::Ask,
    recovery_key::KeyPlace,
    view::{SettingsEvent, SettingsView},
};

const WORKING: &str = "Working";

impl SettingsView {
    pub fn set_recovery(&mut self, status: RecoveryStatus, cx: &mut Context<Self>) {
        self.recovery = status;
        cx.notify();
    }

    pub fn set_keys(
        &mut self,
        saved: bool,
        backup: bool,
        verified_only: bool,
        cx: &mut Context<Self>,
    ) {
        self.keys = Some((saved, backup));
        self.verified_only = Some(verified_only);
        cx.notify();
    }

    fn this_device_verified(&self) -> Option<bool> {
        self.sessions
            .as_ref()?
            .iter()
            .find(|session| session.device.current)
            .map(|session| session.device.verified)
    }

    pub(super) fn render_encryption(&self, cx: &mut Context<Self>) -> Page {
        let recovery = self.recovery;
        let verified = self.this_device_verified();
        let locked = recovery == RecoveryStatus::Incomplete;
        let checking = "Checking";
        let summary = vec![
            match verified {
                Some(true) => status(icons::SHIELD_CHECK, "This device", "Verified", true),
                Some(false) => status(icons::SHIELD_ALERT, "This device", "Not verified", false),
                None => status(icons::SHIELD_LOCK, "This device", checking, true),
            },
            match recovery {
                RecoveryStatus::Unknown => status(icons::KEY, "Cross-signing", checking, true),
                RecoveryStatus::Incomplete | RecoveryStatus::Unverified => {
                    status(icons::KEY, "Cross-signing", "Locked on this device", false)
                }
                _ => status(icons::KEY, "Cross-signing", "Ready", true),
            },
            match recovery {
                RecoveryStatus::Enabled => status(icons::LOCK, "Recovery", "Set up", true),
                RecoveryStatus::Disabled | RecoveryStatus::Unverified => {
                    status(icons::LOCK, "Recovery", "Not set up", false)
                }
                RecoveryStatus::Incomplete => status(
                    icons::LOCK,
                    "Recovery",
                    "Set up, needs your key here",
                    false,
                ),
                RecoveryStatus::Unfinished => {
                    status(icons::LOCK, "Recovery", "Not fully saved", false)
                }
                RecoveryStatus::Unknown => status(icons::LOCK, "Recovery", checking, true),
            },
            match self.keys {
                Some((true, _)) => status(
                    icons::KEY,
                    concat!("Recovery key in ", keyring!()),
                    "Saved",
                    true,
                ),
                Some((false, _)) => status(
                    icons::KEY,
                    concat!("Recovery key in ", keyring!()),
                    "Not saved",
                    recovery != RecoveryStatus::Enabled,
                ),
                None => status(
                    icons::KEY,
                    concat!("Recovery key in ", keyring!()),
                    checking,
                    true,
                ),
            },
            match self.keys {
                Some((_, true)) => status(icons::DOWNLOAD, "Key backup", "On", true),
                Some((_, false)) => status(icons::DOWNLOAD, "Key backup", "Off", locked),
                None => status(icons::DOWNLOAD, "Key backup", checking, true),
            },
        ];
        let making = self.shown_key.is_waiting();
        let mut actions = Vec::new();
        match recovery {
            RecoveryStatus::Incomplete => actions.push(row(
                "Unlock with your recovery key",
                concat!("Enter the key you saved when you set up recovery. It is then kept in your ", keyring!(), " so this device unlocks by itself."),
                button("unlock-messages", "Unlock", true, Box::new(|this, _, window, cx| this.ask(Ask::UnlockMessages, window, cx)), cx),
            )),
            RecoveryStatus::Disabled => actions.push(row(
                "Set up recovery",
                concat!("Makes a recovery key so you can read your messages on new devices. The key is kept in your ", keyring!(), "."),
                button("set-up-recovery", "Set up", true, Box::new(|this, _, _, _| {
                    this.show_key_at(KeyPlace::Actions);
                    this.client.enable_recovery();
                }), cx),
            )),
            RecoveryStatus::Unfinished => actions.push(row(
                "Finish setting up recovery",
                "This device can read your messages, but your key backup is not fully saved in recovery. This saves it again with a new recovery key.",
                button("finish-recovery", if making { WORKING } else { "Finish" }, true, Box::new(|this, _, _, cx| {
                    this.make_key(KeyPlace::Actions, SecurityCommand::ChangeRecoveryKey, cx);
                }), cx),
            )),
            RecoveryStatus::Enabled | RecoveryStatus::Unverified | RecoveryStatus::Unknown => {}
        }
        let missing = self.keys.is_some_and(|(saved, _)| !saved);
        if recovery == RecoveryStatus::Enabled && missing {
            actions.push(row(
                "Add your recovery key",
                "This device doesn't have it yet. Kova needs it to sync your drafts. Another device shows it in the same place.",
                button(
                    "add-key",
                    "Add",
                    true,
                    Box::new(|this, _, window, cx| this.ask(Ask::UnlockMessages, window, cx)),
                    cx,
                ),
            ));
        }
        actions.extend(self.render_prompt_for(|ask| matches!(ask, Ask::UnlockMessages), cx));
        if verified == Some(false) || locked {
            actions.push(row(
                "Verify this device",
                "Unlock your messages without a key by scanning a code or comparing emoji with another device where you are logged in.",
                button("verify-device", "Verify", recovery == RecoveryStatus::Unverified || !locked, Box::new(|this, _, _, cx| {
                    this.client.security(SecurityCommand::VerifyOwnDevice(None));
                    cx.emit(SettingsEvent::Close);
                }), cx),
            ));
        }
        let key_open = self.shown_key.is_open(KeyPlace::Actions);
        if !key_open && self.keys.is_some_and(|(saved, _)| saved) {
            actions.push(row(
                "Show recovery key",
                concat!(
                    "Shows the key saved in your ",
                    keyring!(),
                    ", so you can copy it somewhere safe."
                ),
                button(
                    "show-key",
                    "Show",
                    false,
                    Box::new(|this, _, _, _| {
                        this.show_key_at(KeyPlace::Actions);
                        this.client.security(SecurityCommand::ShowRecoveryKey);
                    }),
                    cx,
                ),
            ));
        }
        actions.extend(self.render_key(KeyPlace::Actions, cx));
        if actions.is_empty() {
            actions.push(note("Everything is set up. There is nothing to do here."));
        }
        let mut advanced = Vec::new();
        if let Some(on) = self.verified_only {
            advanced.push(row(
                "Only send to verified devices",
                "Encrypted messages only go to devices their owner has verified. Turn this off if you need to reach an old app or a bot. Kova reconnects when you change it.",
                switch(
                    "verified-only",
                    on,
                    move |this, _| {
                        this.client
                            .security(SecurityCommand::SetVerifiedOnly(!on));
                    },
                    cx,
                ),
            ));
        }
        if matches!(
            recovery,
            RecoveryStatus::Enabled | RecoveryStatus::Unfinished
        ) {
            advanced.push(row(
                "Change recovery key",
                concat!(
                    "Makes a new key and saves it in your ",
                    keyring!(),
                    ". The old key stops working."
                ),
                button(
                    "change-key",
                    if making { WORKING } else { "Change" },
                    false,
                    Box::new(|this, _, _, cx| {
                        this.make_key(KeyPlace::Advanced, SecurityCommand::ChangeRecoveryKey, cx);
                    }),
                    cx,
                ),
            ));
        }
        advanced.push(row(
            "Reset encryption",
            "Last resort when you have no other device and no recovery key. Messages you could not read before stay unreadable.",
            danger_button("reset-encryption", "Reset", Box::new(|this, _, window, cx| this.ask(Ask::ResetEncryption, window, cx)), cx),
        ));
        advanced.extend(self.render_key(KeyPlace::Advanced, cx));
        let backup = self.keys.is_some_and(|(_, backup)| backup);
        let mut keys = vec![
            row(
                "Key backup",
                "Keeps your message keys on your homeserver, encrypted, so new devices can read older messages.",
                if backup {
                    danger_button(
                        "backup-off",
                        "Turn off",
                        Box::new(|this, _, window, cx| this.ask(Ask::BackupOff, window, cx)),
                        cx,
                    )
                } else {
                    button(
                        "backup-on",
                        "Turn on",
                        false,
                        Box::new(|this, _, _, _| {
                            this.show_key_at(KeyPlace::MessageKeys);
                            this.client.security(SecurityCommand::SetKeyBackup(true));
                        }),
                        cx,
                    )
                },
            ),
            row(
                "Export keys",
                "Saves your message keys to a file, protected with a passphrase.",
                button(
                    "export-keys",
                    "Export",
                    false,
                    Box::new(|this, _, window, cx| this.ask(Ask::ExportKeys, window, cx)),
                    cx,
                ),
            ),
            row(
                "Import keys",
                "Reads a key file from Kova, Element or another Matrix app.",
                button(
                    "import-keys",
                    "Import",
                    false,
                    Box::new(|this, _, window, cx| this.import_keys(window, cx)),
                    cx,
                ),
            ),
        ];
        keys.extend(self.render_key(KeyPlace::MessageKeys, cx));
        page(
            "Encryption",
            "Keep your encrypted messages readable on every device you log in to.",
            vec![
                group("Status", summary),
                group("Actions", actions),
                group("Message keys", keys),
                group("Advanced", advanced),
            ],
        )
    }

    fn import_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let window = window.window_handle();
        files::pick_one("Import", cx, move |_, path, cx| {
            let view = cx.entity();
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, cx| {
                    view.update(cx, |this, cx| this.ask(Ask::ImportKeys(path), window, cx))
                });
            });
        });
    }
}
