use std::sync::Arc;

use gpui::{Context, Pixels, Point, Window};
use kova_core::ChannelKind;

use crate::icons;

use super::{Entry, Item, MenuAction};
use crate::chat::{ChatView, server::ServerAction};

const DEEPEST: u8 = 7;

impl ChatView {
    pub fn open_category_menu(
        &mut self,
        id: Arc<str>,
        depth: u8,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(space_id) = self.place.space().cloned() else {
            return;
        };
        let item =
            |icon, label: &'static str, action| Item::new(icon, label, MenuAction::Server(action));
        let create = |kind| ServerAction::CreateChannel {
            space_id: space_id.clone(),
            kind,
            parent: Some(id.clone()),
        };
        let mut entries = Vec::new();
        if self.may_manage(&id) {
            entries.push(Entry::Item(item(
                icons::CHANNEL,
                "Create room",
                create(ChannelKind::Room),
            )));
            if depth < DEEPEST {
                entries.push(Entry::Item(item(
                    icons::FOLDER_PLUS,
                    "Create category inside",
                    create(ChannelKind::Category),
                )));
            }
            entries.push(Entry::Separator);
        }
        if self.is_member(&id) {
            entries.push(Entry::Item(item(
                icons::SETTINGS,
                "Category settings",
                ServerAction::ChannelSettings {
                    room_id: id.clone(),
                },
            )));
        }
        if self.may_arrange(&id) {
            entries.extend([Entry::Item(Item::new(
                icons::FOLDER_MOVE,
                "Move to category",
                MenuAction::MoveMenu {
                    space_id: space_id.clone(),
                    room_id: id.clone(),
                    position,
                },
            ))]);
        }
        self.open_menu(position, entries, window, cx);
    }
}
