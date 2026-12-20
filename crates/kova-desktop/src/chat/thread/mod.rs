mod composer;
mod list;
mod panel;
mod summary;

use std::sync::Arc;

use crate::zoom::px;
use gpui::{Context, FollowMode, ListAlignment, ListState, Subscription, Window, prelude::*};
use kova_core::{
    Applied, ListChange, ListFollower, ListKind, MessageId, PersonalDataChoice, PickedFile,
    ThreadCommand, ThreadEvent, TimelineItem,
};

use crate::{input::TextInput, settings::Settings};

use super::{
    ChatView,
    attachments::Pending,
    player::Player,
    timeline::{Growing, Row, album_heads, extend_tail},
};
use composer::Slot;

pub use list::ThreadList;
pub use summary::{SummaryRow, render as render_summary};

pub const THREAD_ROWS: usize = usize::MAX / 2;
const OVERDRAW: f32 = 400.0;
const PLACEHOLDER: &str = "Reply in thread";

pub struct Thread {
    root_id: Arc<str>,
    pub rows: Vec<Row>,
    follow: ListFollower,
    pub list_state: ListState,
    loading: bool,
    reached_start: bool,
    pub slot: Slot,
    pub active: bool,
    pub growing: Growing,
    _subscriptions: [Subscription; 3],
}

impl Thread {
    pub fn pending(&mut self) -> std::slice::IterMut<'_, Pending> {
        self.slot.pending()
    }
}

impl ChatView {
    pub fn open_listed_thread(
        &mut self,
        root_id: Arc<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_thread(root_id, window, cx);
        self.side_changed(cx);
    }

    pub fn open_thread(&mut self, root_id: Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_thread_list();
        self.close_search();
        self.close_pins();
        self.start_thread(root_id, window, cx);
        self.side_changed(cx);
    }

    fn start_thread(&mut self, root_id: Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_room.is_none() {
            return;
        }
        if self
            .thread
            .as_ref()
            .is_some_and(|thread| thread.root_id == root_id)
        {
            self.activate_thread(true, cx);
            self.refocus_composer = true;
            cx.notify();
            return;
        }
        self.close_thread(cx);
        let input = cx.new(|cx| TextInput::multi_line(PLACEHOLDER, cx));
        let list_state = ListState::new(0, ListAlignment::Bottom, px(OVERDRAW));
        list_state.set_follow_mode(FollowMode::Tail);
        let view = cx.weak_entity();
        list_state.set_scroll_handler(move |event, _, cx| {
            if event.visible_range.start == 0 {
                let _ = view.update(cx, |view, _| view.load_older_replies());
            }
        });
        let subscriptions = [
            cx.subscribe_in(
                &input,
                window,
                |this, input, _: &crate::input::Submitted, window, cx| this.send(input, window, cx),
            ),
            cx.observe_in(&input, window, |this, input, window, cx| {
                this.composer_changed(&input, window, cx)
            }),
            cx.subscribe(&input, |this, _, files: &crate::input::PastedFiles, cx| {
                this.paste_files(files, cx)
            }),
        ];
        self.thread = Some(Thread {
            root_id: root_id.clone(),
            rows: Vec::new(),
            follow: ListFollower::default(),
            list_state,
            loading: true,
            reached_start: false,
            slot: Slot::new(input),
            active: false,
            growing: Growing::default(),
            _subscriptions: subscriptions,
        });
        self.client.thread(ThreadCommand::Open(root_id));
        self.activate_thread(true, cx);
        self.refocus_composer = true;
        cx.notify();
    }

    pub fn close_thread(&mut self, cx: &mut Context<Self>) {
        if self.thread.is_none() {
            return;
        }
        self.activate_thread(false, cx);
        if self.player.as_ref().is_some_and(Player::is_in_thread) {
            self.stop_player();
        }
        self.histories.retain(|history| !history.is_in_thread());
        self.thread = None;
        self.client.thread(ThreadCommand::Close);
        self.refocus_composer = true;
        cx.notify();
    }

    pub fn thread_event(&mut self, event: ThreadEvent, cx: &mut Context<Self>) {
        match event {
            ThreadEvent::Timeline { root_id, changes } => {
                self.apply_thread_timeline(&root_id, changes, cx)
            }
            ThreadEvent::HistoryLoaded {
                root_id,
                reached_start,
            } => {
                if let Some(thread) = self
                    .thread
                    .as_mut()
                    .filter(|thread| thread.root_id == root_id)
                {
                    thread.loading = false;
                    thread.reached_start = reached_start;
                    let list = &thread.list_state;
                    let fits = list.max_offset_for_scrollbar().y <= px(0.0);
                    if fits || list.logical_scroll_top().item_ix == 0 {
                        self.load_older_replies();
                    }
                }
            }
            ThreadEvent::Listed {
                room_id,
                threads,
                more,
            } => self.threads_loaded(&room_id, threads, more, cx),
        }
    }

    pub fn row_at(&self, index: usize) -> Option<&Row> {
        match index.checked_sub(THREAD_ROWS) {
            Some(index) => self.thread.as_ref()?.rows.get(index),
            None => self.rows.get(index),
        }
    }

    pub fn thread_row_index(&self, id: &MessageId) -> Option<usize> {
        let thread = self.thread.as_ref()?;
        thread
            .rows
            .iter()
            .position(|row| matches!(row, Row::Message(message) if &message.id == id))
            .map(|index| THREAD_ROWS + index)
    }

    pub fn active_rows(&self) -> &[Row] {
        match &self.thread {
            Some(thread) if thread.active => &thread.rows,
            _ => &self.rows,
        }
    }

    pub fn active_thread(&self) -> Option<Arc<str>> {
        self.thread
            .as_ref()
            .filter(|thread| thread.active)
            .map(|thread| thread.root_id.clone())
    }

    pub fn is_thread_open(&self, root_id: &str) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| *thread.root_id == *root_id)
    }

    pub fn composing_in_thread(&self) -> bool {
        self.thread.as_ref().is_some_and(|thread| thread.active)
    }

    pub fn activate_pane_of(&mut self, index: usize, cx: &mut Context<Self>) {
        self.activate_thread(index >= THREAD_ROWS, cx);
    }

    pub fn send_text(
        &mut self,
        body: String,
        reply_to: Option<MessageId>,
        mentions: Vec<kova_core::Mention>,
    ) {
        if self.composing_in_thread() {
            self.client.thread(ThreadCommand::Send {
                body,
                reply_to,
                mentions,
            });
        } else {
            self.client.send(body, reply_to, mentions);
        }
    }

    pub fn send_file(
        &mut self,
        file: PickedFile,
        choice: Option<PersonalDataChoice>,
        caption: Option<String>,
    ) {
        let PickedFile { source, details } = file;
        if self.composing_in_thread() {
            self.client.thread(ThreadCommand::Upload {
                source,
                personal_data: choice,
                caption,
                mentions: Vec::new(),
                details,
            });
        } else {
            self.client
                .upload(source, choice, caption, Vec::new(), details);
        }
    }

    pub fn send_files_together(&self, files: Vec<PickedFile>, choice: Option<PersonalDataChoice>) {
        if self.composing_in_thread() {
            self.client.thread(ThreadCommand::UploadFiles {
                files,
                personal_data: choice,
            });
        } else {
            self.client.upload_files(files, choice);
        }
    }

    pub fn send_sticker_to(&self, sticker: kova_core::Sticker) {
        if self.composing_in_thread() {
            self.client.thread(ThreadCommand::SendSticker(sticker));
        } else {
            self.client.send_sticker(sticker);
        }
    }

    pub fn open_thread_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let root = match self.row_at(index) {
            Some(Row::Message(row)) => row.id.event_id().map(Arc::from),
            _ => None,
        };
        if let Some(root) = root {
            self.open_thread(root, window, cx);
        }
    }

    fn load_older_replies(&mut self) {
        let Some(thread) = &mut self.thread else {
            return;
        };
        if thread.loading || thread.reached_start {
            return;
        }
        thread.loading = true;
        self.client.thread(ThreadCommand::LoadOlder);
    }

    fn apply_thread_timeline(
        &mut self,
        root_id: &str,
        changes: Vec<ListChange<TimelineItem>>,
        cx: &mut Context<Self>,
    ) {
        let clock_24h = cx.global::<Settings>().clock_24h;
        let nicknames = crate::people::map(cx);
        let Some(thread) = self
            .thread
            .as_mut()
            .filter(|thread| &*thread.root_id == root_id)
        else {
            return;
        };
        let mut added = Vec::new();
        let mut tail = None;
        for change in changes {
            let change = change.map(|item| Row::new(item, &self.zone, clock_24h, &nicknames));
            let (range, count) = match thread.follow.apply(change, &mut thread.rows) {
                Applied::Changed(range, count) => (range, count),
                Applied::Ignored => continue,
                Applied::Broken => {
                    self.client.list_broken(ListKind::Thread);
                    continue;
                }
            };
            thread.list_state.splice(range.clone(), count);
            thread.growing.splice(&range, count);
            tail = extend_tail(tail, &range, count, thread.rows.len());
            added.push(THREAD_ROWS + range.start..THREAD_ROWS + range.start + count);
        }
        for range in &added {
            let end = (range.end - THREAD_ROWS).min(thread.rows.len());
            let start = (range.start - THREAD_ROWS).min(end);
            for head in album_heads(&thread.rows, start..end) {
                thread.list_state.remeasure_items(head..head + 1);
            }
        }
        if let Some(tail) = tail {
            self.make_room(true, tail, cx);
        }
        for range in added {
            self.request_media(range.clone());
            self.request_embeds(range, cx);
        }
        self.player_follows_rows(true);
        self.edits_follow_rows(true);
        cx.notify();
    }
}
