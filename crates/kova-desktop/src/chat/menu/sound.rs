use std::sync::Arc;

use gpui::{Context, Window};
use kova_core::{Sound, SoundPlace};

use crate::{
    call::{OpenPackMenu, OpenSoundMenu},
    icons,
};

use super::{Entry, Item, MenuAction};
use crate::chat::ChatView;

pub enum SoundAction {
    Preview(Sound),
    Edit {
        place: SoundPlace,
        sound: Sound,
    },
    Remove {
        place: SoundPlace,
        shortcode: Arc<str>,
    },
    Everywhere {
        place: SoundPlace,
        on: bool,
    },
}

impl ChatView {
    pub fn open_sound_menu(
        &mut self,
        menu: &OpenSoundMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = |icon, label, action| Item::new(icon, label, MenuAction::Sound(action));
        let mut entries = vec![Entry::Item(item(
            icons::PLAY,
            "Play for me only",
            SoundAction::Preview(menu.sound.clone()),
        ))];
        if menu.can_edit {
            entries.push(Entry::Item(item(
                icons::EDIT,
                "Edit",
                SoundAction::Edit {
                    place: menu.place.clone(),
                    sound: menu.sound.clone(),
                },
            )));
            entries.push(Entry::Separator);
            entries.push(Entry::Item(
                item(
                    icons::DELETE,
                    "Remove",
                    SoundAction::Remove {
                        place: menu.place.clone(),
                        shortcode: menu.sound.shortcode.clone(),
                    },
                )
                .danger(),
            ));
        }
        self.open_menu(menu.position, entries, window, cx);
    }

    pub fn open_pack_menu(
        &mut self,
        menu: &OpenPackMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = SoundAction::Everywhere {
            place: menu.place.clone(),
            on: !menu.everywhere,
        };
        let item = Item::new(icons::MUSIC, "Use in every call", MenuAction::Sound(action));
        let entries = vec![Entry::Item(item.checked(menu.everywhere))];
        self.open_menu(menu.position, entries, window, cx);
    }

    pub(super) fn run_sound_action(
        &mut self,
        action: SoundAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.soundboard(cx).update(cx, |board, cx| match action {
            SoundAction::Preview(sound) => board.preview(sound),
            SoundAction::Edit { place, sound } => board.edit(place, sound, window, cx),
            SoundAction::Remove { place, shortcode } => board.remove(place, shortcode),
            SoundAction::Everywhere { place, on } => board.set_everywhere(place, on),
        });
    }
}
