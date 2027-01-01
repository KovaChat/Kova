use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, rgb};
use kova_core::Chime;

use crate::{icons, theme, ui::icon_button, zoom};

use super::{
    MAX_TEXT_SIZE, MIN_TEXT_SIZE, Settings,
    controls::{Page, button, group, note, page, row},
    pages::{FIELD_WIDTH, Toggle, field_switch, toggle},
    view::SettingsView,
};

const GAP: f32 = 8.0;
const TEXT_SIZE_STEP: f32 = 1.0;
const VALUE_WIDTH: f32 = 48.0;

impl SettingsView {
    #[cfg(not(target_family = "wasm"))]
    fn set_font(&mut self, family: String, cx: &mut Context<Self>) {
        self.update(|settings| settings.font_family = family, cx);
    }

    #[cfg(target_family = "wasm")]
    fn set_font(&mut self, family: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let usable = crate::web::use_font(family.clone(), cx).await;
            let _ = this.update(cx, |this, cx| match usable {
                Ok(()) => this.update(|settings| settings.font_family = family, cx),
                Err(problem) => {
                    this.status = Some(problem.into());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render_appearance(&self, settings: &Settings, cx: &mut Context<Self>) -> Page {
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
            "Appearance",
            "How Kova looks, moves and sounds. Only on this computer.",
            vec![
                group(
                    "Size and text",
                    vec![
                        row(
                            "Zoom",
                            "Makes everything in Kova bigger or smaller.",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(GAP))
                                .child(button(
                                    "zoom-out",
                                    "-",
                                    false,
                                    Box::new(|this, _, _, cx| {
                                        this.update(
                                            |settings| {
                                                settings.zoom = zoom::clamp(
                                                    settings.zoom.saturating_sub(zoom::STEP),
                                                )
                                            },
                                            cx,
                                        )
                                    }),
                                    cx,
                                ))
                                .child(
                                    div()
                                        .w(px(VALUE_WIDTH))
                                        .flex()
                                        .justify_center()
                                        .text_color(rgb(theme::TEXT))
                                        .child(format!("{}%", settings.zoom)),
                                )
                                .child(button(
                                    "zoom-in",
                                    "+",
                                    false,
                                    Box::new(|this, _, _, cx| {
                                        this.update(
                                            |settings| {
                                                settings.zoom = zoom::clamp(
                                                    settings.zoom.saturating_add(zoom::STEP),
                                                )
                                            },
                                            cx,
                                        )
                                    }),
                                    cx,
                                ))
                                .into_any_element(),
                        ),
                        row(
                            "Message text size",
                            "Size of message text and most labels.",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(GAP))
                                .child(button(
                                    "smaller",
                                    "-",
                                    false,
                                    Box::new(|this, _, _, cx| {
                                        this.update(
                                            |settings| {
                                                settings.text_size = (settings.text_size
                                                    - TEXT_SIZE_STEP)
                                                    .max(MIN_TEXT_SIZE)
                                            },
                                            cx,
                                        )
                                    }),
                                    cx,
                                ))
                                .child(
                                    div()
                                        .w(px(VALUE_WIDTH))
                                        .flex()
                                        .justify_center()
                                        .text_color(rgb(theme::TEXT))
                                        .child(format!("{} px", settings.text_size)),
                                )
                                .child(button(
                                    "larger",
                                    "+",
                                    false,
                                    Box::new(|this, _, _, cx| {
                                        this.update(
                                            |settings| {
                                                settings.text_size = (settings.text_size
                                                    + TEXT_SIZE_STEP)
                                                    .min(MAX_TEXT_SIZE)
                                            },
                                            cx,
                                        )
                                    }),
                                    cx,
                                ))
                                .into_any_element(),
                        ),
                        row(
                            "Font",
                            "Any installed font family, or IBM Plex Sans.",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(GAP))
                                .child(div().w(px(FIELD_WIDTH)).child(self.font.clone()))
                                .child(button(
                                    "apply-font",
                                    "Apply",
                                    true,
                                    Box::new(|this, _, _, cx| {
                                        let family = this.font.read(cx).text().trim().to_string();
                                        if !family.is_empty() {
                                            this.set_font(family, cx);
                                        }
                                    }),
                                    cx,
                                ))
                                .into_any_element(),
                        ),
                    ],
                ),
                group(
                    "Messages",
                    vec![
                        toggle(
                            "compact",
                            "Compact mode",
                            "Less space between message groups.",
                            settings.compact,
                            |s| &mut s.compact,
                            cx,
                        ),
                        toggle(
                            "avatars",
                            "Show avatars",
                            "Profile pictures next to messages.",
                            settings.show_avatars,
                            |s| &mut s.show_avatars,
                            cx,
                        ),
                        toggle(
                            "round-avatars",
                            "Round profile pictures",
                            "Show people and rooms as circles instead of rounded squares.",
                            settings.round_avatars,
                            |s| &mut s.round_avatars,
                            cx,
                        ),
                        toggle(
                            "clock",
                            "24-hour clock",
                            "Show times like 14:05 instead of 2:05 PM.",
                            settings.clock_24h,
                            |s| &mut s.clock_24h,
                            cx,
                        ),
                        toggle(
                            "room-changes",
                            "Show room changes",
                            "Lines like who joined or left, and which settings of the room changed.",
                            settings.show_room_changes,
                            |s| &mut s.show_room_changes,
                            cx,
                        ),
                    ],
                ),
                group(
                    "Spaces",
                    vec![toggle(
                        "unjoined",
                        "Show rooms you have not joined",
                        "List every room of a space, dimmed until you join it.",
                        settings.show_unjoined_channels,
                        |s| &mut s.show_unjoined_channels,
                        cx,
                    )],
                ),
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
                        toggle(
                            "animate",
                            "Animate GIFs",
                            "Play GIFs in the chat. When off they show their first frame.",
                            settings.animate_gifs,
                            |s| &mut s.animate_gifs,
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
