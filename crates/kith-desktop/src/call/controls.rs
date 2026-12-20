use crate::zoom::px;
use gpui::{Div, WeakEntity, div, prelude::*, rgb};
use kith_core::CallState;

use crate::{icons, theme};

use super::{CallView, DEAFEN_SHORTCUT, MUTE_SHORTCUT, button, shortcut_label};

const LIVE_DOT_SIZE: f32 = 6.0;
const LIVE_DOT_INSET: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Controls {
    pub muted: bool,
    pub deafened: bool,
    pub camera: bool,
    pub sharing: bool,
    pub sounds: bool,
    pub sounds_open: bool,
}

impl Controls {
    pub fn of(state: &CallState, sounds_open: bool) -> Self {
        Self {
            muted: state.muted,
            deafened: state.deafened,
            camera: state.camera,
            sharing: state.screen_share.is_some(),
            sounds: state.sounds,
            sounds_open,
        }
    }
}

pub fn controls(call: &WeakEntity<CallView>, state: Controls, size: f32, icon_size: f32) -> Div {
    let sharing = state.sharing;
    let (mute_icon, mute_color, mute_label) = if state.muted {
        (icons::MICROPHONE_OFF, theme::ERROR, "Unmute")
    } else {
        (icons::MICROPHONE, theme::TEXT, "Mute")
    };
    let (deafen_icon, deafen_color, deafen_label) = if state.deafened {
        (icons::HEADPHONES_OFF, theme::ERROR, "Undeafen")
    } else {
        (icons::HEADPHONES, theme::TEXT, "Deafen")
    };
    let (camera_icon, camera_color, camera_label) = if state.camera {
        (icons::VIDEO, theme::TEXT_BRIGHT, "Turn off camera")
    } else {
        (icons::VIDEO_OFF, theme::TEXT, "Turn on camera")
    };
    let screen_label = if sharing {
        "Stop sharing"
    } else {
        "Share your screen"
    };
    let on = |action: fn(&mut CallView, &mut gpui::Context<CallView>)| {
        let call = call.clone();
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
            let _ = call.update(cx, action);
        }
    };
    div()
        .flex()
        .items_center()
        .child(
            button(
                "mute",
                mute_icon,
                mute_color,
                shortcut_label(mute_label, MUTE_SHORTCUT),
                size,
                icon_size,
            )
            .on_click(on(|call, cx| call.toggle_mute(cx))),
        )
        .child(
            button(
                "deafen",
                deafen_icon,
                deafen_color,
                shortcut_label(deafen_label, DEAFEN_SHORTCUT),
                size,
                icon_size,
            )
            .on_click(on(|call, cx| call.toggle_deafen(cx))),
        )
        .child(
            button(
                "camera",
                camera_icon,
                camera_color,
                camera_label,
                size,
                icon_size,
            )
            .when(state.camera, |this| this.bg(rgb(theme::SELECTED)))
            .on_click(on(|call, _| call.toggle_camera())),
        )
        .child(
            button(
                "screen",
                icons::SCREEN_SHARE,
                if sharing {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT
                },
                screen_label,
                size,
                icon_size,
            )
            .when(sharing, |this| {
                this.bg(rgb(theme::SELECTED)).child(
                    div()
                        .absolute()
                        .top(px(LIVE_DOT_INSET))
                        .right(px(LIVE_DOT_INSET))
                        .size(px(LIVE_DOT_SIZE))
                        .rounded_full()
                        .bg(rgb(theme::LIVE)),
                )
            })
            .on_click(if sharing {
                on(CallView::stop_share)
            } else {
                on(CallView::open_share)
            }),
        )
        .when(state.sounds, |this| {
            this.child(
                button(
                    "soundboard",
                    icons::MUSIC,
                    theme::TEXT,
                    "Soundboard",
                    size,
                    icon_size,
                )
                .when(state.sounds_open, |this| {
                    this.bg(rgb(theme::SELECTED))
                        .text_color(rgb(theme::TEXT_BRIGHT))
                })
                .on_click(on(CallView::toggle_sounds)),
            )
        })
        .child(
            button(
                "leave",
                icons::HANG_UP,
                theme::ERROR,
                "Disconnect",
                size,
                icon_size,
            )
            .on_click(on(|call, _| call.leave())),
        )
}
