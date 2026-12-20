use std::sync::Arc;

use gpui::{App, Context, Pixels, Point, Window};
use kova_core::NotificationMode;

use crate::{
    chat::ChatView,
    notifications::{self, MODES},
};

use super::{Entry, Item, MenuAction};

pub fn notification_entry(room_ids: Vec<Arc<str>>, position: Point<Pixels>, cx: &App) -> Entry {
    let rules = notifications::rules(cx);
    let shared = notifications::shared_mode(&rules, room_ids.iter()).flatten();
    Entry::Item(Item::new(
        notifications::icon(shared),
        "Notifications",
        MenuAction::NotificationMenu { room_ids, position },
    ))
}

impl ChatView {
    pub fn open_notification_menu(
        &mut self,
        room_ids: Vec<Arc<str>>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rules = notifications::rules(cx);
        let shared = notifications::shared_mode(&rules, room_ids.iter());
        let item = |mode: Option<NotificationMode>, label: &'static str| {
            Entry::Item(
                Item::new(
                    notifications::icon(mode),
                    label,
                    MenuAction::SetNotifications {
                        room_ids: room_ids.clone(),
                        mode,
                    },
                )
                .checked(shared == Some(mode)),
            )
        };
        let mut entries: Vec<Entry> = MODES
            .into_iter()
            .map(|mode| item(Some(mode), notifications::label(mode)))
            .collect();
        entries.push(Entry::Separator);
        entries.push(item(None, "Use default"));
        self.open_menu(position, entries, window, cx);
    }
}
