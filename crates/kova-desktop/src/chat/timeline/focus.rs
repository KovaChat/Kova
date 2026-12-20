use std::sync::Arc;

use gpui::{Context, FollowMode, Window};
use kova_core::{ProfileCommand, Reading};

use crate::chat::ChatView;

use super::{Receipts, Row};

const LOAD_NEWER_MARGIN: usize = 5;

#[derive(Default)]
pub struct Focus {
    event: Option<Arc<str>>,
    loading: bool,
    reached_end: bool,
    last_visible: usize,
    reading: Reading,
    window_active: bool,
}

impl Focus {
    pub fn is_set(&self) -> bool {
        self.event.is_some()
    }
}

impl ChatView {
    pub(super) fn open_around(&mut self, event_id: Arc<str>) {
        let Some(room_id) = self.open_room_id() else {
            return;
        };
        self.client.open_at(room_id, event_id.clone());
        self.restart_timeline(Some(event_id));
        self.list_state.set_follow_mode(FollowMode::Normal);
    }

    pub(super) fn open_present(&mut self) -> bool {
        let Some(room_id) = self.open_room_id().filter(|_| self.focus.is_set()) else {
            return false;
        };
        self.client.open_room(room_id);
        self.restart_timeline(None);
        true
    }

    pub fn restart_timeline(&mut self, event: Option<Arc<str>>) {
        self.focus = Focus {
            event,
            window_active: self.focus.window_active,
            ..Focus::default()
        };
        self.rows.clear();
        self.rows_follow.restart();
        self.receipts = Receipts::default();
        self.list_state.reset(0);
        self.loading_history = true;
        self.reached_start = false;
    }

    pub fn timeline_focused(
        &mut self,
        room_id: &str,
        event_id: Option<Arc<str>>,
        cx: &mut Context<Self>,
    ) {
        if !self.is_open(room_id) || self.focus.event == event_id {
            return;
        }
        self.restart_timeline(event_id);
        if !self.focus.is_set() {
            self.list_state.set_follow_mode(FollowMode::Tail);
        }
        cx.notify();
    }

    pub fn newer_loaded(&mut self, room_id: &str, reached_end: bool) {
        if self.is_open(room_id) {
            self.focus.loading = false;
            self.focus.reached_end = reached_end;
        }
    }

    pub(super) fn load_newer_near(&mut self, visible_end: usize) {
        self.focus.last_visible = visible_end;
        if self.focus.is_set()
            && !self.focus.loading
            && !self.focus.reached_end
            && !self.rows.is_empty()
            && visible_end + LOAD_NEWER_MARGIN >= self.rows.len()
        {
            self.focus.loading = true;
            self.client.load_newer();
        }
    }

    pub fn window_activated(&mut self, window: &Window) {
        self.focus.window_active = window.is_window_active();
        self.client
            .profile(ProfileCommand::PausePresence(!self.focus.window_active));
        self.send_reading();
    }

    pub fn room_shown(&mut self, window: &Window) {
        self.focus = Focus {
            window_active: window.is_window_active(),
            ..Focus::default()
        };
        self.send_reading();
    }

    pub(super) fn send_reading(&mut self) {
        if self.focus.is_set() {
            return;
        }
        let reading = if !self.focus.window_active {
            Reading::Paused
        } else if self.marks.is_scrolled_up() {
            let last = self.focus.last_visible.min(self.rows.len());
            let shown = self.rows[..last].iter().rev().find_map(|row| match row {
                Row::Message(row) if row.id.event_id().is_some() => Some(row.id.clone()),
                _ => None,
            });
            match shown {
                Some(id) => Reading::Until(id),
                None => Reading::Paused,
            }
        } else {
            Reading::Newest
        };
        if reading != self.focus.reading {
            self.focus.reading = reading.clone();
            self.client.set_reading(reading);
        }
    }
}
