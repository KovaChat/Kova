use crate::zoom::px;
use gpui::{Context, FollowMode};
use kith_core::{Applied, ListChange, ListKind, TimelineItem};

use crate::settings::Settings;

use super::{
    ChatView,
    timeline::{self, Row},
};

impl ChatView {
    pub(super) fn settings_changed(&mut self, cx: &mut Context<Self>) {
        let settings = cx.global::<Settings>();
        let (clock_24h, show_unjoined, hide_muted) = (
            settings.clock_24h,
            settings.show_unjoined_channels,
            settings.hide_muted_rooms,
        );
        let show_room_changes = settings.show_room_changes;
        if std::mem::replace(&mut self.show_room_changes, show_room_changes) != show_room_changes {
            self.reload_timeline(cx);
        }
        timeline::refresh_times(&mut self.rows, &self.zone, clock_24h);
        self.show_unjoined_channels = show_unjoined;
        self.hide_muted_rooms = hide_muted;
        self.rebuild_navigation();
        self.list_state.remeasure();
        self.sidebar_list.remeasure();
        self.inbox.list.remeasure();
        if let Some(thread) = &self.thread {
            thread.list_state.remeasure();
        }
        cx.notify();
    }

    fn reload_timeline(&mut self, cx: &mut Context<Self>) {
        let Some(room_id) = self.open_room_id() else {
            return;
        };
        self.store_draft(cx);
        self.close_thread(cx);
        self.refocus_composer = false;
        self.restart_timeline(None);
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.client.close_room();
        self.client.open_room(room_id);
    }

    pub fn apply_timeline(
        &mut self,
        room_id: &str,
        changes: Vec<ListChange<TimelineItem>>,
        cx: &mut Context<Self>,
    ) {
        let clock_24h = cx.global::<Settings>().clock_24h;
        if !self.is_open(room_id) {
            return;
        }
        let nicknames = crate::people::map(cx);
        let previous = self.rows.len();
        let mut dirty = None;
        let mut tail = None;
        for change in changes {
            let change = change.map(|item| Row::new(item, &self.zone, clock_24h, &nicknames));
            let (range, count) = match self.rows_follow.apply(change, &mut self.rows) {
                Applied::Changed(range, count) => (range, count),
                Applied::Ignored => continue,
                Applied::Broken => {
                    self.client.list_broken(ListKind::Messages);
                    continue;
                }
            };
            let start = range.start;
            dirty = Some(timeline::extend_dirty(dirty, range.clone(), count));
            self.growing.splice(&range, count);
            self.marks.splice(&range, count);
            tail = timeline::extend_tail(tail, &range, count, self.rows.len());
            self.list_state.splice(range, count);
            self.request_media(start..start + count);
            self.request_embeds(start..start + count, cx);
        }
        if let Some(tail) = tail.filter(|_| !self.loading_history) {
            self.make_room(false, tail, cx);
        }
        if let Some(dirty) = dirty {
            if self.rows[dirty.clone()]
                .iter()
                .any(|row| matches!(row, Row::DayDivider { .. }))
            {
                timeline::refresh_days(&mut self.rows, &self.zone);
            }
            if self.cards(cx).is_some() {
                self.cards_end_albums(cx);
            }
            let next = self.rows[dirty.end..]
                .iter()
                .position(|row| !matches!(row, Row::Hidden));
            if let Some(next) = next.map(|next| dirty.end + next) {
                self.list_state.remeasure_items(next..next + 1);
            }
            for head in timeline::album_heads(&self.rows, dirty.clone()) {
                self.list_state.remeasure_items(head..head + 1);
            }
            self.timeline_changed(dirty.clone(), cx);
            self.refresh_role_names(dirty.clone(), cx);
            self.receipts.update(&self.rows, dirty, previous);
            self.find_reply_label(cx);
            self.player_follows_rows(false);
            self.edits_follow_rows(false);
        }
        cx.notify();
    }

    pub fn history_loaded(&mut self, room_id: &str, reached_start: bool, cx: &mut Context<Self>) {
        if !self.is_open(room_id) {
            return;
        }
        self.loading_history = false;
        self.reached_start = reached_start;
        let fits = self.list_state.max_offset_for_scrollbar().y <= px(0.0);
        if fits || self.list_state.logical_scroll_top().item_ix == 0 {
            self.load_older();
        }
        self.continue_jump();
        cx.notify();
    }
}
