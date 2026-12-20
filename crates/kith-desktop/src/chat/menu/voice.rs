use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, App, Context, Pixels, Point, SharedString, Window, div, prelude::*, rgb};

use crate::{
    call::volumes,
    icons, theme,
    ui::{SliderTrack, volume_slider},
};

use super::{Entry, Item, MenuAction};
use crate::chat::ChatView;

const PADDING_X: f32 = 8.0;
const PADDING_Y: f32 = 6.0;
const GAP: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sound {
    Voice,
    Stream,
    Soundboard,
}

pub struct VolumeEntry {
    user_id: Arc<str>,
    sound: Sound,
    track: SliderTrack,
}

impl VolumeEntry {
    fn entry(user_id: &Arc<str>, sound: Sound) -> Entry {
        Entry::Volume(Self {
            user_id: user_id.clone(),
            sound,
            track: SliderTrack::default(),
        })
    }

    pub fn render(&self, index: usize, cx: &App) -> AnyElement {
        let person = volumes::of(&self.user_id, cx);
        let (label, volume) = match self.sound {
            Sound::Voice => ("Volume", person.voice),
            Sound::Stream => ("Stream volume", person.stream),
            Sound::Soundboard => ("Soundboard volume", person.soundboard),
        };
        let (user_id, sound) = (self.user_id.clone(), self.sound);
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .px(px(PADDING_X))
            .py(px(PADDING_Y))
            .text_size(px(theme::LABEL_TEXT_SIZE))
            .text_color(rgb(theme::TEXT_SECONDARY))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(label)
                    .child(format!("{volume}%")),
            )
            .child(volume_slider(
                ("menu-volume", index),
                volume,
                &self.track,
                move |volume, cx| match sound {
                    Sound::Voice => volumes::set_voice(&user_id, volume, cx),
                    Sound::Stream => volumes::set_stream(&user_id, volume, cx),
                    Sound::Soundboard => volumes::set_soundboard(&user_id, volume, cx),
                },
                volumes::save,
            ))
            .into_any_element()
    }
}

impl ChatView {
    pub(super) fn sound_entries(&self, user_id: &Arc<str>, cx: &App) -> Vec<Entry> {
        let Some(shares) = self.call.read(cx).shares_sound(user_id) else {
            return Vec::new();
        };
        let person = volumes::of(user_id, cx);
        let mut entries = vec![Entry::Separator];
        if let Some((device, watched)) = self.call.read(cx).offered_stream(user_id) {
            entries.push(Entry::Item(Item::new(
                icons::SCREEN_SHARE,
                if watched {
                    "Stop watching"
                } else {
                    "Watch stream"
                },
                MenuAction::WatchStream {
                    device,
                    watch: !watched,
                },
            )));
        }
        entries.push(VolumeEntry::entry(user_id, Sound::Voice));
        if shares {
            entries.push(VolumeEntry::entry(user_id, Sound::Stream));
        }
        if self.call.read(cx).has_sounds() {
            entries.push(VolumeEntry::entry(user_id, Sound::Soundboard));
        }
        entries.push(Entry::Item(
            Item::new(
                icons::VOLUME_OFF,
                "Mute for me",
                MenuAction::MuteForMe(user_id.clone()),
            )
            .checked(person.muted),
        ));
        entries
    }

    pub fn open_voice_menu(
        &mut self,
        user_id: Arc<str>,
        name: SharedString,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut entries = vec![Entry::Item(Item::new(
            icons::ACCOUNT,
            "Profile",
            MenuAction::Profile {
                user_id: user_id.clone(),
                position,
            },
        ))];
        if *user_id != *self.user_id {
            entries.push(Entry::Item(Item::new(
                icons::MESSAGE,
                "Message",
                MenuAction::Message(user_id.clone()),
            )));
            let nickname = MenuAction::Nickname {
                user_id: user_id.clone(),
                name,
                position,
            };
            entries.push(Entry::Item(Item::new(
                icons::ACCOUNT_EDIT,
                "Nickname",
                nickname,
            )));
        }
        entries.extend(self.sound_entries(&user_id, cx));
        self.open_menu(position, entries, window, cx);
    }
}
