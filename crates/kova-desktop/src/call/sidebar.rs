use crate::zoom::px;
use gpui::{AnyElement, Div, SharedString, div, prelude::*, rgb};
use kova_core::CallParticipant;

use crate::{
    icons::{self, Icon},
    theme,
};

pub const PARTICIPANT_AVATAR_SIZE: f32 = 18.0;
pub const MEMBER_ROW_HEIGHT: f32 = 28.0;
const INDENT: f32 = 36.0;
const PADDING: f32 = 18.0;
const GAP: f32 = 8.0;
const RING_WIDTH: f32 = 2.0;
const QUIET_OPACITY: f32 = 0.6;
const STATE_ICON_SIZE: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
    pub speaking: bool,
    pub muted: bool,
    pub deafened: bool,
    pub camera: bool,
    pub screen_share: bool,
}

impl Voice {
    pub const SILENT: Self = Self {
        speaking: false,
        muted: true,
        deafened: true,
        camera: false,
        screen_share: false,
    };

    pub fn merge(self, device: &CallParticipant) -> Self {
        Self {
            speaking: self.speaking || device.speaking,
            muted: self.muted && device.muted,
            deafened: self.deafened && device.deafened,
            camera: self.camera || device.camera,
            screen_share: self.screen_share || device.screen_share,
        }
    }
}

pub fn silenced_icon() -> Div {
    div()
        .flex_none()
        .text_size(px(STATE_ICON_SIZE))
        .text_color(rgb(theme::ERROR))
        .child(icons::VOLUME_OFF)
}

pub fn member_row(
    avatar: AnyElement,
    name: SharedString,
    voice: Option<Voice>,
    silenced: bool,
) -> AnyElement {
    let speaking = voice.is_some_and(|voice| voice.speaking);
    let quiet = voice.is_some_and(|voice| voice.muted);
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .w_full()
        .h(px(MEMBER_ROW_HEIGHT))
        .pl(px(INDENT))
        .pr(px(PADDING))
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(if quiet {
            theme::TEXT_SECONDARY
        } else {
            theme::TEXT
        }))
        .child(
            div()
                .relative()
                .flex_none()
                .when(quiet, |this| this.opacity(QUIET_OPACITY))
                .child(avatar)
                .when(speaking, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset(px(-RING_WIDTH))
                            .border(px(RING_WIDTH))
                            .border_color(rgb(theme::LIVE))
                            .rounded(px(
                                crate::avatar::radius(PARTICIPANT_AVATAR_SIZE) + RING_WIDTH
                            )),
                    )
                }),
        )
        .child(div().flex_1().min_w_0().truncate().child(name))
        .when(silenced, |this| this.child(silenced_icon()))
        .children(voice.map(state_icons))
        .into_any_element()
}

pub fn state_icons(voice: Voice) -> impl IntoElement {
    let icon = |glyph: Icon, color: u32| div().flex_none().text_color(rgb(color)).child(glyph);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP / 2.0))
        .text_size(px(STATE_ICON_SIZE))
        .when(voice.screen_share, |this| {
            this.child(icon(icons::SCREEN_SHARE, theme::MUTED))
        })
        .when(voice.camera, |this| {
            this.child(icon(icons::VIDEO, theme::MUTED))
        })
        .when(voice.muted && !voice.deafened, |this| {
            this.child(icon(icons::MICROPHONE_OFF, theme::ERROR))
        })
        .when(voice.deafened, |this| {
            this.child(icon(icons::HEADPHONES_OFF, theme::ERROR))
        })
}

#[cfg(test)]
mod tests {
    use kova_core::MediaEncryption;

    use super::*;

    fn device(speaking: bool, muted: bool, camera: bool) -> CallParticipant {
        CallParticipant {
            device: "device".into(),
            user_id: "@bob:localhost".into(),
            name: "Bob".into(),
            avatar: None,
            speaking,
            muted,
            deafened: false,
            camera,
            screen_share: false,
            encryption: MediaEncryption::Off,
            key_index: None,
            own: false,
            sound: None,
        }
    }

    #[test]
    fn devices_of_one_person_merge_into_one_voice_state() {
        let voice = [device(false, true, false), device(true, false, true)]
            .iter()
            .fold(Voice::SILENT, Voice::merge);
        assert!(voice.speaking && voice.camera);
        assert!(!voice.muted && !voice.deafened);
        let muted = [device(false, true, false)]
            .iter()
            .fold(Voice::SILENT, Voice::merge);
        assert!(muted.muted && !muted.deafened);
    }
}
