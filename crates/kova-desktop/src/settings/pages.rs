use crate::zoom::px;
use gpui::{AnyElement, ClipboardItem, Context, SharedString, div, prelude::*, rgb};

use crate::{autostart, theme};

use super::{
    Settings,
    controls::{Page, button, group, note, page, row, switch},
    view::{Section, SettingsView},
};

const GAP: f32 = 8.0;
pub(super) const FIELD_WIDTH: f32 = 180.0;
const KEY_PADDING: f32 = 6.0;
const SHORTCUTS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Navigation",
        &[
            ("Ctrl+K", "Find a room, direct message, space or person"),
            ("Ctrl+N", "Join a room or message someone"),
            ("Alt+Up / Alt+Down", "Previous or next room"),
            ("Alt+Shift+Up / Alt+Shift+Down", "Previous or next space"),
            ("Ctrl+U", "Show who is in the room"),
            ("Ctrl+J", "Jump to a date in the room"),
            ("Shift+Escape", "Mark all rooms of the open space as read"),
        ],
    ),
    (
        "Messages",
        &[
            ("Enter", "Send the message"),
            ("Shift+Enter", "New line"),
            (
                "Up / Ctrl+Up",
                "Edit your last message, from an empty message box",
            ),
            ("Ctrl+V", "Paste text, images or files"),
            ("Ctrl+Z", "Undo what you typed"),
            ("Ctrl+Shift+Z / Ctrl+Y", "Redo what you undid"),
            ("Ctrl+Shift+G", "Open the GIF browser"),
            (
                "Tab / Shift+Tab",
                "Next or previous field, or button of a code block",
            ),
            ("Escape", "Cancel a reply or edit, close a dialog"),
        ],
    ),
    (
        "GIFs",
        &[
            ("Arrows", "Move between GIFs"),
            ("Enter", "Send the GIF"),
            ("Ctrl+Enter", "Send it and stay in the GIF browser"),
            ("Shift+Enter", "Insert its link"),
            ("Tab / Shift+Tab", "Next or previous view"),
            ("Ctrl+S", "Add to or remove from the favorites"),
            ("Ctrl+T", "Tag the GIF"),
        ],
    ),
    (
        "Calls",
        &[
            ("Ctrl+Shift+M", "Mute or unmute"),
            ("Ctrl+Shift+D", "Deafen or undeafen"),
            ("Ctrl+Shift+C", "Turn the camera on or off"),
            ("Ctrl+Shift+S", "Share your screen or stop sharing"),
            ("Ctrl+Shift+H", "Leave the call"),
            ("Escape", "Close the screen share dialog"),
        ],
    ),
    (
        "App",
        &[
            ("Ctrl+,", "Open settings"),
            ("Ctrl+= / Ctrl+-", "Zoom in or out"),
            ("Ctrl+0", "Reset the zoom"),
            ("Ctrl+Q", "Quit"),
        ],
    ),
];

pub(super) type Toggle = fn(&mut Settings) -> &mut bool;

impl SettingsView {
    fn toggle_autostart(&mut self, cx: &mut Context<Self>) {
        self.status = autostart::set(!self.autostart)
            .err()
            .map(|error| format!("Couldn't change the startup setting: {error}").into());
        self.autostart = autostart::is_enabled();
        cx.notify();
    }

    pub(super) fn render_section(&self, cx: &mut Context<Self>) -> Page {
        let settings = cx.global::<Settings>().clone();
        match self.shown_section(cx) {
            Section::Homeserver => self.render_homeserver(cx),
            Section::Accounts => self.render_accounts(cx),
            Section::Bridges => self.render_bridges(cx),
            Section::Account => self.render_account_page(cx),
            Section::Sessions => self.render_sessions_page(cx),
            Section::Identity => self.render_identity(cx),
            Section::BlockLists => self.render_block_lists(cx),
            Section::Appearance => self.render_appearance(&settings, cx),
            Section::Notifications => self.render_notifications(&settings, cx),
            Section::Voice => self.render_voice(&settings, cx),
            Section::Privacy => page(
                "Privacy",
                "Control what other people can see about your activity.",
                vec![
                    group(
                        "What others see",
                        vec![
                            toggle(
                                "receipts",
                                "Send read receipts",
                                "Others see how far you have read.",
                                settings.read_receipts,
                                |s| &mut s.read_receipts,
                                cx,
                            ),
                            toggle(
                                "typing",
                                "Send typing notices",
                                "Others see when you are typing.",
                                settings.typing_notices,
                                |s| &mut s.typing_notices,
                                cx,
                            ),
                        ],
                    ),
                    self.render_ignored(cx),
                    group(
                        "Files you send",
                        vec![toggle(
                            "remove-location-data",
                            "Always remove location data",
                            "Kova removes it from pictures and videos before they are sent, with names and serial numbers. Otherwise it asks.",
                            settings.always_remove_location_data,
                            |s| &mut s.always_remove_location_data,
                            cx,
                        )],
                    ),
                    super::media_previews::render(cx),
                    group(
                        "Hide my IP address",
                        vec![
                            toggle(
                                "hide-address-calls",
                                "In calls",
                                match self.relay {
                                    Some(true) => {
                                        "Calls without a call server go through the relay of your homeserver, so the other person can't see your address. This adds delay and can make sound and video a lot worse. Your homeserver supports this."
                                    }
                                    Some(false) => {
                                        "Your homeserver has no relay, so it does not support this. Calls without a call server fail while this is on."
                                    }
                                    None => {
                                        "Calls without a call server go through a relay of your homeserver, so the other person can't see your address. This adds delay and can make sound and video a lot worse, and not every homeserver has one."
                                    }
                                },
                                settings.hide_address_in_calls,
                                |s| &mut s.hide_address_in_calls,
                                cx,
                            ),
                            toggle(
                                "hide-address",
                                "In direct files",
                                match self.relay {
                                    Some(true) => {
                                        "Files you send directly go through the relay of your homeserver. This is slower. Your homeserver supports this."
                                    }
                                    Some(false) => {
                                        "Your homeserver has no relay, so it does not support this. Files you send directly fail while this is on."
                                    }
                                    None => {
                                        "Files you send directly go through a relay of your homeserver. This is slower, and not every homeserver has one."
                                    }
                                },
                                settings.hide_address,
                                |s| &mut s.hide_address,
                                cx,
                            ),
                        ],
                    ),
                    group(
                        "Problem reports",
                        vec![render_problem_reports(&settings, cx)],
                    ),
                    group(
                        "Links",
                        vec![
                            toggle(
                                "previews",
                                "Show link previews and GIFs",
                                "GIF links load from the GIF site, videos and sounds from theirs once you press play. Everything else comes from your homeserver, so the linked site never sees you.",
                                settings.link_previews,
                                |s| &mut s.link_previews,
                                cx,
                            ),
                            toggle(
                                "encrypted-link-previews",
                                "Preview links in encrypted rooms",
                                "Your homeserver sees the link when it makes the preview. The rest of the message stays private.",
                                settings.encrypted_link_previews,
                                |s| &mut s.encrypted_link_previews,
                                cx,
                            ),
                        ],
                    ),
                ],
            ),
            Section::Gifs => self.render_gifs(cx),
            Section::Emoji => self.render_emoji_section(cx),
            Section::Encryption => self.render_encryption(cx),
            Section::Shortcuts => page(
                "Keyboard shortcuts",
                "Everything you can do without the mouse.",
                SHORTCUTS
                    .iter()
                    .map(|(title, shortcuts)| {
                        group(
                            title,
                            shortcuts
                                .iter()
                                .map(|(keys, action)| row(*action, "", keycaps(keys)))
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            Section::Support => self.render_support(cx),
            Section::About => self.render_about(cx),
            Section::Advanced => page(
                "Advanced",
                "Settings you rarely need to change.",
                vec![
                    self.render_updates(cx),
                    group(
                        "Startup",
                        vec![row(
                            "Open Kova when you log in",
                            "Kova starts in the background. Open its window from the tray icon.",
                            switch("autostart", self.autostart, Self::toggle_autostart, cx),
                        )],
                    ),
                    group(
                        "Graphics",
                        vec![toggle(
                            "integrated-gpu",
                            "Use the integrated GPU only",
                            "On laptops with two GPUs, render on the integrated one so the other stays asleep. Takes effect after a restart.",
                            settings.integrated_gpu,
                            |s| &mut s.integrated_gpu,
                            cx,
                        )],
                    ),
                    group(
                        "Files",
                        vec![row(
                            "Settings file",
                            format!(
                                "{}. Plain text, safe to edit while the app is closed.",
                                super::path()
                                    .map(|path| path.display().to_string())
                                    .unwrap_or_else(|| "No config folder found".into())
                            ),
                            button(
                                "copy-path",
                                "Copy path",
                                false,
                                Box::new(|this, _, _, cx| {
                                    if let Some(path) = super::path() {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            path.display().to_string(),
                                        ));
                                        this.status = Some("Copied the settings file path.".into());
                                        cx.notify();
                                    }
                                }),
                                cx,
                            ),
                        )],
                    ),
                ],
            ),
        }
    }

    fn render_ignored(&self, cx: &mut Context<Self>) -> AnyElement {
        let ignored = crate::people::ignored(cx);
        if ignored.is_empty() {
            return group(
                "Ignored people",
                vec![note(
                    "You aren't ignoring anyone. Right-click a person to ignore them, and their messages and invites are hidden.",
                )],
            );
        }
        group(
            "Ignored people",
            ignored
                .iter()
                .enumerate()
                .map(|(index, user_id)| {
                    let id = user_id.clone();
                    let name = self
                        .ignored
                        .iter()
                        .find(|person| person.user_id == *user_id)
                        .map_or_else(|| user_id.clone(), |person| person.name.clone());
                    row(
                        crate::people::name(user_id, SharedString::from(name), cx),
                        user_id.to_string(),
                        button(
                            ("unignore", index),
                            "Stop ignoring",
                            false,
                            Box::new(move |this, _, _, _| {
                                this.client.set_ignored(id.clone(), false)
                            }),
                            cx,
                        ),
                    )
                })
                .collect(),
        )
    }
}

pub(super) fn render_problem_reports(
    settings: &Settings,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let on = settings.problem_reports == Some(true);
    row(
        "Send anonymous problem reports",
        "Sent when Kova crashes, freezes or can't do something. They help the development of Kova by a LOT. A report has the place in the code and details of your system, never your messages, names or account.",
        switch(
            "crash-reports",
            on,
            move |this, cx| {
                this.update(|settings| settings.problem_reports = Some(!on), cx);
                crate::settings::apply_problem_reports(&this.client, !on);
            },
            cx,
        ),
    )
}

pub(super) fn toggle(
    id: &'static str,
    label: &'static str,
    description: &'static str,
    on: bool,
    field: Toggle,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    row(label, description, field_switch(id, on, field, cx))
}

pub(super) fn field_switch(
    id: &'static str,
    on: bool,
    field: Toggle,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    switch(
        id,
        on,
        move |this, cx| {
            this.update(
                |settings| {
                    let value = field(settings);
                    *value = !*value;
                },
                cx,
            )
        },
        cx,
    )
}

fn keycaps(keys: &'static str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(GAP / 2.0))
        .children(keys.split(' ').map(|part| {
            if part == "/" {
                return div()
                    .text_color(rgb(theme::DIM))
                    .child("or")
                    .into_any_element();
            }
            div()
                .px(px(KEY_PADDING))
                .rounded(px(theme::SMALL_RADIUS))
                .bg(rgb(theme::FIELD))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(part)
                .into_any_element()
        }))
        .into_any_element()
}
