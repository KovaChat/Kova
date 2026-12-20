use std::{borrow::Cow, sync::Arc};

use gpui::{Context, SharedString, Window};
use kova_core::{
    Applied, Channel, ExploreCommand, ListChange, ListKind, RoomSummary, SpaceSummary,
};
use rustc_hash::FxHashMap;

use super::{
    ChatView,
    invites::Page,
    navigation::{self, Navigation, RailPlace, SidebarRow},
};

impl ChatView {
    pub fn apply_rooms(
        &mut self,
        changes: Vec<ListChange<RoomSummary>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rights = self.watched_rights();
        for change in changes {
            if self.rooms_follow.apply(change, &mut self.rooms) == Applied::Broken {
                self.client.list_broken(ListKind::Rooms);
            }
        }
        self.adopt_category_rooms(false);
        self.rebuild_navigation();
        self.explore_rooms_changed();
        self.watch_presence(cx);
        if let Some(open) = &mut self.open_room
            && let Some(fresh) = self.rooms.iter().find(|room| room.id == open.id)
        {
            if fresh.name != open.name {
                let name = crate::people::room_name(fresh.direct_user.as_deref(), &fresh.name, cx);
                self.composer.update(cx, |composer, cx| {
                    composer.set_placeholder(format!("Message {name}"), cx)
                });
            }
            *open = fresh.clone();
        }
        self.rights_followed(rights, window, cx);
        if let Some(pending) = self.pending_open.clone()
            && self
                .rooms
                .iter()
                .any(|room| room.id == pending && !room.invited)
        {
            self.pending_open = None;
            self.open_joined(pending, window, cx);
        }
        cx.notify();
    }

    pub fn apply_spaces(&mut self, spaces: Vec<SpaceSummary>, cx: &mut Context<Self>) {
        self.raw_spaces = spaces;
        self.adopt_category_rooms(true);
        match self.place.space() {
            Some(selected) if self.spaces.iter().any(|space| &space.id == selected) => {
                self.client.load_channels(selected.clone());
            }
            Some(_) => {
                self.place = RailPlace::Direct;
                self.channels.clear();
                self.sorting = None;
            }
            None => {}
        }
        self.rebuild_navigation();
        cx.notify();
    }

    pub fn apply_channels(
        &mut self,
        space_id: &str,
        channels: Vec<Channel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.place.space().map(|id| &**id) != Some(space_id) {
            return;
        }
        self.channels_loaded = true;
        if self.channels == channels && !self.open_on_load {
            cx.notify();
            return;
        }
        self.channels = channels;
        self.sorting = None;
        self.rebuild_navigation();
        if self.open_on_load {
            self.open_remembered(window, cx);
        }
        if self.open_on_load {
            self.close_room();
        }
        cx.notify();
    }

    pub fn rooms_loaded(&mut self, cx: &mut Context<Self>) {
        self.rooms_loaded = true;
        cx.notify();
    }

    pub fn is_loading_rooms(&self) -> bool {
        self.navigation.sidebar.is_empty()
            && match self.place.space() {
                Some(_) => !self.channels_loaded,
                None => !self.rooms_loaded,
            }
    }

    pub fn select_space(&mut self, space: Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        self.select_place(RailPlace::Space(space), window, cx);
    }

    pub fn select_place(&mut self, place: RailPlace, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave_pages() {
            cx.notify();
        }
        self.switch_place(place, true, window, cx);
    }

    pub fn switch_place(
        &mut self,
        place: RailPlace,
        open_last: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.place == place {
            return;
        }
        self.channels.clear();
        self.channels_loaded = place.space().is_none();
        if let Some(space) = place.space() {
            self.client.load_channels(space.clone());
        }
        self.place = place;
        if self.page == Some(Page::Inbox) {
            self.show_page(None);
        }
        self.rebuild_navigation();
        self.watch_presence(cx);
        self.open_on_load = open_last;
        if open_last {
            self.open_remembered(window, cx);
        }
        cx.notify();
    }

    pub fn open_remembered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let remembered = self.last_rooms.get(&self.place).cloned();
        let joined = |id: &Arc<str>| {
            self.rooms
                .iter()
                .any(|room| &room.id == id && !room.invited)
        };
        let target = remembered.filter(|id| joined(id)).or_else(|| {
            self.navigation.sidebar.iter().find_map(|row| match row {
                SidebarRow::Room(room) if room.joined => Some(room.id.clone()),
                _ => None,
            })
        });
        if let Some(target) = target {
            self.open_on_load = false;
            self.open(&target, window, cx);
        }
    }

    pub fn step_space(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let rail = &self.navigation.rail;
        let current = rail
            .iter()
            .position(|item| item.place == self.place)
            .unwrap_or(0);
        let index = (current as isize + step).rem_euclid(rail.len() as isize) as usize;
        let place = rail[index].place.clone();
        self.select_place(place, window, cx);
    }

    pub fn space_title(&self) -> SharedString {
        let open = |item: &&navigation::RailItem| item.place == self.place;
        self.navigation.rail.iter().find(open).map_or_else(
            || navigation::DIRECT_MESSAGES.into(),
            |item| item.name.clone(),
        )
    }

    pub fn thread_mentions_changed(
        &mut self,
        mentions: Arc<FxHashMap<Arc<str>, u32>>,
        cx: &mut Context<Self>,
    ) {
        self.thread_mentions = mentions;
        self.rebuild_navigation();
        cx.notify();
    }

    pub fn navigation_of(&self, channels: &[Channel]) -> Navigation {
        let mut counted = with_threads(&self.rooms, &self.thread_mentions);
        if !self.policies.lists.is_empty() {
            let lists = &self.policies.lists;
            counted
                .to_mut()
                .retain(|room| !lists.iter().any(|list| list.room_id == room.id));
        }
        let mut navigation = Navigation::build(
            &counted,
            &self.spaces,
            channels,
            &self.place,
            self.show_unjoined_channels,
            &self.notification_rules,
            &self.space_names,
        );
        let open = self.open_room.as_ref().map(|room| &room.id);
        navigation.mark_offers(&self.offers, open);
        if self.hide_muted_rooms {
            navigation::hide_muted(&mut navigation.sidebar);
        }
        navigation
    }

    pub fn rebuild_navigation(&mut self) {
        self.navigation = self.navigation_of(&self.channels);
        let gone = |item: &navigation::RailItem| item.place != RailPlace::Rooms;
        if self.place == RailPlace::Rooms && self.navigation.rail.iter().all(gone) {
            self.place = RailPlace::Direct;
            self.navigation = self.navigation_of(&self.channels);
        }
        let scroll = self.sidebar_list.logical_scroll_top();
        self.sidebar_list.reset(self.navigation.sidebar.len());
        self.sidebar_list.scroll_to(scroll);
        self.arrange_sorted();
        for parent in std::mem::take(&mut self.navigation.unnamed) {
            self.space_names.insert(parent.id.clone(), None);
            self.client.explore(ExploreCommand::SpaceName {
                id: parent.id,
                via: parent.via,
            });
        }
    }
}

pub fn with_threads<'a>(
    rooms: &'a [RoomSummary],
    mentions: &FxHashMap<Arc<str>, u32>,
) -> Cow<'a, [RoomSummary]> {
    if mentions.values().all(|count| *count == 0) {
        return Cow::Borrowed(rooms);
    }
    let mut rooms = rooms.to_vec();
    for room in &mut rooms {
        let added = mentions.get(&room.id).copied().unwrap_or(0);
        room.unread_mentions = room.unread_mentions.saturating_add(added);
    }
    Cow::Owned(rooms)
}
