use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*};
use kith_core::Chime;

use crate::{icons, ui::icon_button};

use super::{
    Settings,
    controls::{Page, group, note, page, row},
    pages::{Toggle, field_switch, toggle},
    view::SettingsView,
};

const GAP: f32 = 8.0;

impl SettingsView {
    pub(super) fn render_customization(&self, settings: &Settings, cx: &mut Context<Self>) -> Page {
        let mut sounds = Vec::new();
        if settings.plays_notification_sounds() {
            sounds.push(sound(
                ("message-sounds", "Messages", ""),
                Chime::Message,
                settings.message_sounds,
                |s| &mut s.message_sounds,
                cx,
            ));
            sounds.push(sound(
                ("invite-sounds", "Invites", ""),
                Chime::Invite,
                settings.invite_sounds,
                |s| &mut s.invite_sounds,
                cx,
            ));
        } else {
            sounds.push(note(
                "Messages and invites are silent because notifications or their sound are off under Notifications.",
            ));
        }
        sounds.push(sound(
            ("call-sounds", "Incoming calls", ""),
            Chime::Call,
            settings.call_sounds,
            |s| &mut s.call_sounds,
            cx,
        ));
        sounds.push(sound(
            (
                "mute-sounds",
                "Mute and deafen",
                "When you mute or deafen yourself. Only you hear it.",
            ),
            Chime::Mute,
            settings.mute_sounds,
            |s| &mut s.mute_sounds,
            cx,
        ));
        page(
            "Customization",
            "Fine-tune how Kith moves and sounds. Only on this computer.",
            vec![
                group(
                    "Motion",
                    vec![
                        toggle(
                            "animations",
                            "Animations",
                            "Pictures, messages and call tiles move to their new place.",
                            settings.animations,
                            |s| &mut s.animations,
                            cx,
                        ),
                        toggle(
                            "smooth-scrolling",
                            "Smooth scrolling",
                            "The mouse wheel glides instead of jumping.",
                            settings.smooth_scrolling,
                            |s| &mut s.smooth_scrolling,
                            cx,
                        ),
                    ],
                ),
                group("Sounds", sounds),
            ],
        )
    }
}

fn sound(
    (id, label, description): (&'static str, &'static str, &'static str),
    chime: Chime,
    on: bool,
    field: Toggle,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    row(
        label,
        description,
        div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(
                icon_button((id, 0usize), icons::PLAY, "Play the sound")
                    .on_click(move |_, _, _| chime.preview()),
            )
            .child(field_switch(id, on, field, cx))
            .into_any_element(),
    )
}
