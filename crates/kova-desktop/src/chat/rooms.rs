use std::sync::Arc;

use gpui::{App, BorrowAppContext, Context, Focusable, SharedString, Window};
use kova_core::MembershipChange;

use crate::emoji::EmojiStore;

use super::{
    ChatView,
    compose::Compose,
    navigation::{RailPlace, SidebarRow},
    timeline,
};

const EMBED_CACHE_LIMIT: usize = 256;

impl ChatView {
    pub fn release_pictures(&mut self, cx: &mut Context<Self>) {
        self.media.clear(cx);
        self.release_embeds(cx);
    }

    fn release_embeds(&mut self, cx: &mut Context<Self>) {
        for (_, embed) in self.embeds.drain() {
            embed.release(cx);
        }
    }
    pub fn joined(&mut self, room_id: Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(space) = self.place.space().cloned() {
            self.client.load_channels(space);
        }
        if self.join_dialog.take().is_some() {
            self.refocus_composer = true;
        }
        let ready = self
            .rooms
            .iter()
            .any(|room| room.id == room_id && !room.invited);
        if ready {
            self.pending_open = None;
            self.open_joined(room_id, window, cx);
        } else {
            self.pending_open = Some(room_id);
        }
    }

    pub fn open_joined(&mut self, room_id: Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        let is_space = self.spaces.iter().any(|space| space.id == room_id)
            || self
                .rooms
                .iter()
                .any(|room| room.id == room_id && room.is_space);
        if is_space {
            self.select_space(room_id, window, cx);
        } else {
            self.open_anywhere(room_id, window, cx);
        }
    }

    pub fn is_open(&self, room_id: &str) -> bool {
        self.open_room
            .as_ref()
            .is_some_and(|room| &*room.id == room_id)
    }

    pub fn decline(&mut self, room_id: Arc<str>) {
        self.client
            .change_membership(MembershipChange::Leave(room_id));
    }

    pub fn is_showing(&self, room_id: &str) -> bool {
        self.is_open(room_id)
    }

    pub fn room_name(&self, room_id: &str, cx: &App) -> Option<SharedString> {
        let room = self.rooms.iter().find(|room| &*room.id == room_id)?;
        Some(crate::people::room_name(
            room.direct_user.as_deref(),
            &room.name,
            cx,
        ))
    }

    pub fn open_room_id(&self) -> Option<Arc<str>> {
        self.open_room.as_ref().map(|room| room.id.clone())
    }

    pub fn open_anywhere(
        &mut self,
        room_id: Arc<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let space = self
            .spaces
            .iter()
            .find(|space| space.rooms.contains(&room_id))
            .map(|space| space.id.clone())
            .or_else(|| self.server.space_of_created(&room_id));
        let loose = self
            .rooms
            .iter()
            .any(|room| room.id == room_id && !room.is_direct && !room.invited);
        let place = match space {
            None if loose => RailPlace::Rooms,
            space => space.into(),
        };
        self.switch_place(place, false, window, cx);
        self.open(&room_id, window, cx);
    }

    pub fn open(&mut self, room_id: &Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave_pages() {
            cx.notify();
        }
        if self.is_open(room_id) {
            return;
        }
        let Some(room) = self.rooms.iter().find(|room| &room.id == room_id).cloned() else {
            self.pending_open = Some(room_id.clone());
            self.client
                .change_membership(MembershipChange::Join(room_id.clone()));
            return;
        };
        if room.knocked {
            self.open_card(room_id.clone(), window, cx);
            return;
        }
        if room.invited {
            self.pending_open = Some(room_id.clone());
            self.client
                .change_membership(MembershipChange::Join(room_id.clone()));
            return;
        }
        if self.gifs.read(cx).is_open() {
            self.gifs.update(cx, |gifs, cx| gifs.close(window, cx));
        }
        self.store_draft(cx);
        self.send_after_probe = false;
        self.saved_draft = kova_core::Draft::default();
        self.show_page(None);
        self.close_thread(cx);
        self.close_thread_list();
        self.park_attachments();
        self.pending = self.parked_files.remove(&room.id).unwrap_or_default();
        self.dock = self.parked_docks.remove(&room.id);
        self.rows.clear();
        self.rows_follow.restart();
        self.revealed.clear();
        self.unfolded.clear();
        self.unhidden.clear();
        self.histories.clear();
        self.compose = Compose::New;
        self.settle_bar();
        self.growing = timeline::Growing::default();
        self.media.clear(cx);
        self.stop_player();
        self.recording = None;
        self.composer_error = None;
        if self.embeds.len() > EMBED_CACHE_LIMIT {
            self.release_embeds(cx);
        }
        self.viewer = None;
        self.typing.clear();
        self.excluded = None;
        self.load_members(room.id.clone());
        self.list_state.reset(0);
        self.marks = timeline::Marks::default();
        self.receipts = timeline::Receipts::default();
        self.reset_pins();
        self.loading_history = true;
        self.reached_start = false;
        self.composer.update(cx, |composer, cx| {
            let name = crate::people::room_name(room.direct_user.as_deref(), &room.name, cx);
            composer.set_placeholder(format!("Message {name}"), cx);
            composer.clear(window, cx);
        });
        let focus = self.composer.focus_handle(cx);
        window.focus(&focus, cx);
        self.client.open_room(room.id.clone());
        self.room_shown(window);
        self.completion = None;
        cx.update_global::<EmojiStore, _>(|store, _| store.set_room(Some(room.id.clone())));
        self.last_rooms.insert(self.place.clone(), room.id.clone());
        self.switcher
            .update(cx, |switcher, _| switcher.visited(room.id.clone()));
        self.save_places(cx);
        self.call
            .update(cx, |call, cx| call.room_opened(room.id.clone(), cx));
        self.add_menu = false;
        self.open_room = Some(room);
        cx.notify();
    }

    pub fn step_room(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let rooms: Vec<&Arc<str>> = self
            .navigation
            .sidebar
            .iter()
            .filter_map(|row| match row {
                SidebarRow::Room(room) if room.joined => Some(&room.id),
                _ => None,
            })
            .collect();
        if rooms.is_empty() {
            return;
        }
        let current = self
            .open_room
            .as_ref()
            .and_then(|open| rooms.iter().position(|id| **id == open.id));
        let index = match current {
            Some(index) => (index as isize + step).rem_euclid(rooms.len() as isize) as usize,
            None => 0,
        };
        let id = rooms[index].clone();
        self.open(&id, window, cx);
    }

    pub fn load_older(&mut self) {
        if self.open_room.is_none() || self.loading_history || self.reached_start {
            return;
        }
        self.loading_history = true;
        self.client.load_older();
    }
}
