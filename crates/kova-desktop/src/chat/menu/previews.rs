use std::sync::Arc;

use gpui::{Context, Pixels, Point, Window};

use super::{Entry, Item, MenuAction};
use crate::{
    chat::ChatView,
    icons,
    media_previews::{self, ROOM_CHOICES},
};

impl ChatView {
    pub fn open_previews_menu(
        &mut self,
        room_id: &Arc<str>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = media_previews::room(room_id, cx);
        let icons = [icons::IMAGE, icons::EYE, icons::EYE_OFF];
        let entries = ROOM_CHOICES
            .into_iter()
            .zip(icons)
            .map(|((previews, label), icon)| {
                let action = MenuAction::SetPreviews {
                    room_id: room_id.clone(),
                    previews,
                };
                Entry::Item(Item::new(icon, label, action).checked(previews == current))
            })
            .collect();
        self.open_menu(position, entries, window, cx);
    }
}
