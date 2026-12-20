use std::{cell::RefCell, sync::Arc, time::Duration};

use gpui::{Context, SharedString};
use kova_core::{Member, MemberListing, ServerCommand, ServerMember};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::people;

use super::{
    super::{ChatView, server::MemberRow, timeline},
    pages::{self, MemberPages},
};

const SEARCH_DELAY: Duration = Duration::from_millis(150);
const SUGGESTIONS: usize = 20;

#[derive(Default)]
pub struct Crowd {
    others: usize,
    can_kick: bool,
    can_ban: bool,
    pages: Option<MemberPages>,
    names: FxHashMap<Arc<str>, SharedString>,
    asked: RefCell<FxHashSet<Arc<str>>>,
    suggestions: Vec<Member>,
    searched: Option<String>,
    search: u64,
}

impl Crowd {
    pub fn update(&mut self, listing: &MemberListing) {
        self.others = (listing.total as usize).saturating_sub(listing.members.len());
        if self.others == 0 {
            self.pages = None;
        }
        self.can_kick = listing.can_kick_others;
        self.can_ban = listing.can_ban_others;
    }

    pub fn others(&self) -> usize {
        self.pages.as_ref().map_or(self.others, MemberPages::total)
    }

    pub fn total(&self) -> usize {
        self.others
    }

    pub fn is_large(&self) -> bool {
        self.others > 0
    }

    pub fn row(&self, position: usize) -> Option<&MemberRow> {
        self.pages.as_ref()?.get(position)
    }

    pub fn shown(&self) -> impl Iterator<Item = &MemberRow> {
        self.pages.iter().flat_map(MemberPages::rows)
    }

    pub fn suggestions(&self) -> &[Member] {
        &self.suggestions
    }

    pub fn close(&mut self) {
        self.pages = None;
    }

    fn member(&self, member: ServerMember) -> Member {
        Member {
            user_id: member.user_id,
            name: member.name,
            avatar: member.avatar,
            power_level: member.power_level,
            can_kick: self.can_kick,
            can_ban: self.can_ban,
        }
    }
}

impl ChatView {
    pub fn show_crowd(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let Some(room) = self
            .open_room
            .as_ref()
            .filter(|_| self.crowd.is_large())
            .map(|room| room.id.clone())
        else {
            return;
        };
        let others = self.crowd.others;
        if self.crowd.pages.is_none() {
            let mut pages = MemberPages::new(room, others);
            pages.search(self.roster.query.clone(), &people::map(cx), &self.client);
            self.crowd.pages = Some(pages);
        }
        if let Some(pages) = &mut self.crowd.pages {
            pages.show(range, &self.client);
        }
    }

    pub fn search_crowd_pages(&mut self, query: &str, cx: &mut Context<Self>) {
        if let Some(pages) = &mut self.crowd.pages {
            pages.search(query.to_owned(), &people::map(cx), &self.client);
        }
    }

    pub fn member_page(
        &mut self,
        id: u64,
        room_id: &str,
        total: usize,
        members: Vec<ServerMember>,
        cx: &mut Context<Self>,
    ) {
        let nicknames = people::map(cx);
        if id == self.crowd.search {
            self.crowd.suggestions = members
                .into_iter()
                .map(|member| self.crowd.member(member))
                .collect();
            self.refresh_mentions(cx);
            return;
        }
        if let Some(panel) = self.server.open_panel(room_id) {
            panel.page_loaded(id, total, members.clone(), &nicknames);
        }
        if let Some(pages) = &mut self.crowd.pages
            && pages.loaded(id, total, members, &nicknames)
        {
            self.watch_presence(cx);
        }
    }

    pub fn search_crowd(&mut self, query: &str, cx: &mut Context<Self>) {
        if !self.crowd.is_large() || self.crowd.searched.as_deref() == Some(query) {
            return;
        }
        let query = query.to_owned();
        self.crowd.searched = Some(query.clone());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                let Some(room) = &this.open_room else {
                    return;
                };
                if this.crowd.searched.as_ref() == Some(&query) {
                    let nicknamed = pages::nicknamed(&query, &people::map(cx));
                    this.crowd.search = pages::find(
                        &this.client,
                        room.id.clone(),
                        query,
                        nicknamed,
                        0..SUGGESTIONS,
                    );
                }
            });
        })
        .detach();
    }

    pub fn refresh_role_names(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let mut rows = std::mem::take(&mut self.rows);
        if timeline::refresh_role_names(&mut rows[range], &people::map(cx), &|user_id| {
            self.member_name(user_id).map(|name| name.as_ref().into())
        }) {
            cx.notify();
        }
        self.rows = rows;
    }

    pub fn member_name(&self, user_id: &str) -> Option<SharedString> {
        if let Some(member) = self.find_member(user_id) {
            return Some(member.name.clone());
        }
        if let Some(name) = self.crowd.names.get(user_id) {
            return Some(name.clone());
        }
        let room = self.open_room.as_ref()?;
        if self.crowd.is_large() && self.crowd.asked.borrow_mut().insert(user_id.into()) {
            self.client.server(ServerCommand::CheckMembers {
                room_id: room.id.clone(),
                users: vec![user_id.into()],
            });
        }
        None
    }

    pub fn people_checked(
        &mut self,
        room_id: &str,
        members: Vec<ServerMember>,
        cx: &mut Context<Self>,
    ) {
        let open = self.open_room.as_ref();
        if open.is_some_and(|room| *room.id == *room_id) {
            self.crowd.names.extend(
                members
                    .into_iter()
                    .map(|member| (member.user_id, member.name.into())),
            );
            self.refresh_role_names(0..self.rows.len(), cx);
        }
    }

    pub fn moderation_of(&self, user_id: &str) -> (bool, bool) {
        let (kick, ban) = match self.find_member(user_id) {
            Some(person) => (person.member.can_kick, person.member.can_ban),
            None if self.crowd.is_large() && *user_id != *self.user_id => {
                (self.crowd.can_kick, self.crowd.can_ban)
            }
            None => (false, false),
        };
        (
            kick && self.may_here(|rights| rights.kick),
            ban && self.may_here(|rights| rights.ban),
        )
    }
}
