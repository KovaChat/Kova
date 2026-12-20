use std::sync::Arc;

use gpui::{App, Context, SharedString, Window};
use kova_core::{LinkTarget, MessageId, parse_link};

use super::{
    ChatView,
    timeline::{MessageRow, Row},
};

impl ChatView {
    pub fn hidden_reason(&self, row: &MessageRow, cx: &App) -> Option<SharedString> {
        let shown = row
            .id
            .event_id()
            .is_some_and(|event_id| self.unhidden.contains(event_id));
        if shown || *row.sender_id == *self.user_id {
            return None;
        }
        crate::block_lists::person(&row.sender_id, cx)
    }

    pub fn follows_hidden(&self, index: usize, cx: &App) -> bool {
        (0..index)
            .rev()
            .map_while(|index| self.row_at(index))
            .find(|row| !matches!(row, Row::Hidden))
            .is_some_and(|row| match row {
                Row::Message(message) => self.hidden_reason(message, cx).is_some(),
                _ => false,
            })
    }

    pub fn unhide_run(&mut self, index: usize, cx: &mut Context<Self>) {
        let keys: Vec<Arc<str>> = (index..)
            .map_while(|index| self.row_at(index))
            .filter(|row| !matches!(row, Row::Hidden))
            .map_while(|row| match row {
                Row::Message(message) if self.hidden_reason(message, cx).is_some() => {
                    message.id.event_id().map(Arc::from)
                }
                _ => None,
            })
            .collect();
        self.unhidden.extend(keys);
        self.list_state.remeasure();
        if let Some(thread) = &self.thread {
            thread.list_state.remeasure();
        }
        cx.notify();
    }

    pub fn unhide(&mut self, key: Arc<str>, cx: &mut Context<Self>) {
        self.unhidden.insert(key);
        cx.notify();
    }

    pub fn reveal(&mut self, id: MessageId, secret: usize, cx: &mut Context<Self>) {
        self.revealed.entry(id).or_default().insert(secret);
        cx.notify();
    }

    pub fn open_link(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        match parse_link(url) {
            Some(LinkTarget::User(user_id)) => {
                let position = window.mouse_position();
                self.open_profile(user_id, None, position, window, cx);
            }
            Some(LinkTarget::Room { address }) => match self.joined_room(&address) {
                Some(room_id) => self.open_joined(room_id, window, cx),
                None => self.open_card(url.into(), window, cx),
            },
            Some(LinkTarget::Message { address, event_id }) => match self.joined_room(&address) {
                Some(room_id) => {
                    self.open_anywhere(room_id, window, cx);
                    self.jump_to_event(event_id, cx);
                }
                None => self.open_card(url.into(), window, cx),
            },
            None => cx.open_url(url),
        }
    }

    fn joined_room(&self, address: &str) -> Option<Arc<str>> {
        self.rooms
            .iter()
            .find(|room| &*room.id == address || room.address.as_deref() == Some(address))
            .map(|room| room.id.clone())
            .or_else(|| {
                self.spaces
                    .iter()
                    .find(|space| &*space.id == address)
                    .map(|space| space.id.clone())
            })
    }
}
