mod render;
mod rows;

use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    App, Context, FocusHandle, KeyBinding, ListAlignment, ListOffset, ListState, Window, actions,
};
use jiff::{Timestamp, ZonedDateTime};
use kith_core::{
    Error, InboxChange, InboxEntry, InboxPage, InboxReason, InboxRequest, MembershipChange,
};

use crate::{avatar::Avatar, block_lists, errors, people, settings::Settings};

use super::{
    ChatView,
    invites::Page,
    navigation::RailPlace,
    search::{Status, marked},
};
use rows::{Entry, Place, Rows, Splice};

const CONTEXT: &str = "Inbox";
const OVERDRAW: f32 = 400.0;
const LOAD_MORE_MARGIN: usize = 6;
const ROOM_WORD: &str = "@room";
const WILDCARDS: [char; 2] = ['*', '?'];

actions!(inbox, [NextEntry, PreviousEntry, OpenEntry, MarkInboxRead]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("down", NextEntry, Some(CONTEXT)),
        KeyBinding::new("up", PreviousEntry, Some(CONTEXT)),
        KeyBinding::new("enter", OpenEntry, Some(CONTEXT)),
        KeyBinding::new("shift-escape", MarkInboxRead, Some(CONTEXT)),
    ]);
}

pub struct Inbox {
    id: u64,
    mentions_only: bool,
    rows: Rows,
    selected: Option<Arc<str>>,
    selected_row: Option<usize>,
    hovered: Option<usize>,
    pub(super) list: ListState,
    focus: FocusHandle,
    status: Status,
    next: Option<Arc<str>>,
}

impl Inbox {
    pub fn new(cx: &mut App) -> Self {
        Self {
            id: 0,
            mentions_only: true,
            rows: Rows::default(),
            selected: None,
            selected_row: None,
            hovered: None,
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            focus: cx.focus_handle(),
            status: Status::Ready,
            next: None,
        }
    }
}

impl ChatView {
    pub fn show_missed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inbox.mentions_only = false;
        self.show_inbox(window, cx);
    }

    pub fn show_inbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_pages();
        self.switch_place(RailPlace::Direct, false, window, cx);
        self.close_room();
        self.show_page(Some(Page::Inbox));
        self.refocus_composer = false;
        window.focus(&self.inbox.focus, cx);
        let view = cx.weak_entity();
        self.inbox.list.set_scroll_handler(move |event, _, cx| {
            let end = event.visible_range.end;
            let _ = view.update(cx, |view, _| view.inbox_scrolled(end));
        });
        self.load_inbox(self.inbox.mentions_only, cx);
    }

    fn load_inbox(&mut self, mentions_only: bool, cx: &mut Context<Self>) {
        self.inbox.id += 1;
        self.inbox.mentions_only = mentions_only;
        self.clear_inbox();
        self.request_inbox();
        cx.notify();
    }

    pub fn close_inbox(&mut self) {
        self.inbox.id += 1;
        self.clear_inbox();
        self.client.close_inbox();
    }

    fn clear_inbox(&mut self) {
        self.inbox.rows = Rows::default();
        self.inbox.selected = None;
        self.inbox.selected_row = None;
        self.inbox.hovered = None;
        self.inbox.list.reset(0);
        self.inbox.next = None;
    }

    fn request_inbox(&mut self) {
        self.inbox.status = Status::Loading;
        self.client.load_inbox(InboxRequest {
            id: self.inbox.id,
            mentions_only: self.inbox.mentions_only,
            from: self.inbox.next.clone(),
        });
    }

    fn inbox_scrolled(&mut self, visible_end: usize) {
        if self.inbox.next.is_some()
            && matches!(self.inbox.status, Status::Ready)
            && visible_end + LOAD_MORE_MARGIN >= self.inbox.rows.list.len()
        {
            self.request_inbox();
        }
    }

    pub fn inbox_loaded(
        &mut self,
        id: u64,
        page: Result<InboxPage, Error>,
        cx: &mut Context<Self>,
    ) {
        if self.inbox.id != id {
            return;
        }
        cx.notify();
        let page = match page {
            Ok(page) => page,
            Err(error) => {
                self.inbox.status = Status::Failed(errors::sentence(&error));
                return;
            }
        };
        self.show_inbox_page(page, cx);
        if self.inbox.rows.list.is_empty() && self.inbox.next.is_some() {
            self.request_inbox();
        }
    }

    pub fn inbox_changed(&mut self, id: u64, changes: Vec<InboxChange>, cx: &mut Context<Self>) {
        if self.inbox.id != id {
            return;
        }
        for change in changes {
            let now = self.inbox_now();
            let splice = match change {
                InboxChange::Added(found) => self
                    .inbox_entry(found, cx)
                    .map(|entry| self.inbox.rows.add(entry, &now)),
                InboxChange::Updated(found) => self
                    .inbox_entry(found, cx)
                    .map(|entry| self.inbox.rows.replace(entry, &now)),
                InboxChange::Removed(event_id) => Some(self.inbox.rows.remove(&event_id, &now)),
                InboxChange::Reset(page) => {
                    self.clear_inbox();
                    self.show_inbox_page(page, cx);
                    None
                }
            };
            if let Some(splice) = splice {
                self.splice_inbox(splice);
            }
        }
        cx.notify();
    }

    fn show_inbox_page(&mut self, page: InboxPage, cx: &App) {
        let entries: Vec<Entry> = page
            .entries
            .into_iter()
            .filter_map(|found| self.inbox_entry(found, cx))
            .collect();
        let now = self.inbox_now();
        let splice = self.inbox.rows.append(entries, &now);
        self.splice_inbox(splice);
        self.inbox.next = page.next;
        self.inbox.status = Status::Ready;
    }

    fn splice_inbox(&mut self, Splice { old, new }: Splice) {
        let top = self.inbox.list.logical_scroll_top();
        let at_top = top.item_ix == 0 && top.offset_in_item <= px(0.0);
        if !old.is_empty() || new > 0 {
            self.inbox.hovered = None;
            self.inbox.list.splice(old, new);
            let selected = self.inbox.selected.as_deref();
            self.inbox.selected_row = selected.and_then(|id| self.inbox.rows.index_of(id));
        }
        if at_top {
            self.inbox.list.scroll_to(ListOffset::default());
        }
    }

    fn inbox_now(&self) -> ZonedDateTime {
        Timestamp::now().to_zoned_datetime(self.zone.clone())
    }

    fn inbox_entry(&self, found: InboxEntry, cx: &App) -> Option<Entry> {
        if block_lists::person(&found.sender_id, cx).is_some() {
            return None;
        }
        let own_names = || vec![self.display_name.to_string(), self.user_id.to_string()];
        let words = match &found.reason {
            InboxReason::Mention | InboxReason::Reply => own_names(),
            InboxReason::RoomMention => vec![ROOM_WORD.to_owned()],
            InboxReason::Keyword(keyword) => vec![longest_part(keyword).to_owned()],
            InboxReason::Direct | InboxReason::Message => Vec::new(),
        };
        let highlights = marked(&found.text, &words);
        let place = self.inbox_place(&found.room_id, &found.room_name, cx);
        let clock_24h = cx.global::<Settings>().clock_24h;
        Some(Entry::new(found, place, highlights, &self.zone, clock_24h))
    }

    fn inbox_place(&self, room_id: &Arc<str>, name: &Arc<str>, cx: &App) -> Place {
        let room = self.rooms.iter().find(|room| room.id == *room_id);
        let direct = room.and_then(|room| room.direct_user.clone());
        let space = self
            .spaces
            .iter()
            .find(|space| space.rooms.contains(room_id));
        Place {
            room_id: room_id.clone(),
            name: match room {
                Some(room) => people::room_name(room.direct_user.as_deref(), &room.name, cx),
                None => name.clone().into(),
            },
            space: space.map(|space| space.name.clone().into()),
            avatar: room
                .and_then(|room| room.avatar.clone())
                .map(|media| Avatar::new(direct.as_deref().unwrap_or(room_id), Some(media)))
                .or_else(|| direct.as_deref().map(|user| Avatar::new(user, None))),
            direct: direct.is_some(),
        }
    }

    fn mark_inbox_read(&mut self, room_ids: Vec<Arc<str>>, cx: &mut Context<Self>) {
        if room_ids.is_empty() {
            return;
        }
        self.inbox.rows.mark_read(&room_ids);
        self.client
            .change_membership(MembershipChange::MarkRead(room_ids));
        cx.notify();
    }

    fn mark_everything_read(&mut self, cx: &mut Context<Self>) {
        let room_ids = self.unread_rooms();
        self.mark_inbox_read(room_ids, cx);
    }

    fn unread_rooms(&self) -> Vec<Arc<str>> {
        let unread = |id: &Arc<str>| self.inbox.rows.is_unread(id);
        self.rooms
            .iter()
            .filter(|room| {
                room.unread_messages > 0
                    || room.unread_mentions > 0
                    || room.marked_unread
                    || unread(&room.id)
            })
            .map(|room| room.id.clone())
            .collect()
    }

    fn step_inbox(&mut self, forward: bool, cx: &mut Context<Self>) {
        let rows = &self.inbox.rows;
        let length = rows.list.len();
        let is_entry = |index: &usize| rows.entry(*index).is_some();
        let next = match (self.inbox.selected_row, forward) {
            (None, true) => (0..length).find(is_entry),
            (None, false) => None,
            (Some(from), true) => (from + 1..length).find(is_entry),
            (Some(from), false) => (0..from).rev().find(is_entry),
        };
        let Some(next) = next else {
            if !forward {
                self.inbox.list.scroll_to_reveal_item(0);
                cx.notify();
            }
            return;
        };
        self.inbox.selected_row = Some(next);
        self.inbox.selected = rows.entry(next).map(|entry| entry.event_id.clone());
        self.inbox.list.scroll_to_reveal_item(next);
        self.inbox_scrolled(next + 1);
        cx.notify();
    }

    fn open_inbox_entry(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.inbox.rows.entry(index) else {
            return;
        };
        let room_id = entry.place.room_id.clone();
        if let Some(thread_id) = entry.thread_id.clone() {
            self.open_anywhere(room_id, window, cx);
            self.open_thread(thread_id, window, cx);
        } else {
            self.open_result(room_id, entry.event_id.clone(), window, cx);
        }
    }
}

fn longest_part(keyword: &str) -> &str {
    keyword
        .split(WILDCARDS)
        .max_by_key(|part| part.len())
        .unwrap_or(keyword)
}
