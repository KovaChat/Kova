use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use kova_core::{Client, NicknameMap, ServerCommand, ServerMember};
use rustc_hash::FxHashMap;

use super::super::server::MemberRow;

const PAGE: usize = 50;
const KEPT_PAGES: usize = 8;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct MemberPages {
    room_id: Arc<str>,
    search: String,
    nicknamed: Vec<Arc<str>>,
    total: usize,
    removed: usize,
    pages: FxHashMap<usize, Vec<MemberRow>>,
    asked: FxHashMap<u64, usize>,
}

pub fn find(
    client: &Client,
    room_id: Arc<str>,
    search: String,
    nicknamed: Vec<Arc<str>>,
    range: Range<usize>,
) -> u64 {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    client.server(ServerCommand::FindMembers {
        id,
        room_id,
        search,
        also: nicknamed,
        offset: range.start,
        limit: range.len(),
    });
    id
}

pub fn nicknamed(search: &str, nicknames: &NicknameMap) -> Vec<Arc<str>> {
    if search.is_empty() {
        return Vec::new();
    }
    nicknames
        .iter()
        .filter(|(_, nickname)| nickname.to_lowercase().contains(search))
        .map(|(user_id, _)| user_id.clone())
        .collect()
}

impl MemberPages {
    pub fn new(room_id: Arc<str>, total: usize) -> Self {
        Self {
            room_id,
            search: String::new(),
            nicknamed: Vec::new(),
            total,
            removed: 0,
            pages: FxHashMap::default(),
            asked: FxHashMap::default(),
        }
    }

    pub fn search(&mut self, search: String, nicknames: &NicknameMap, client: &Client) {
        self.nicknamed = nicknamed(&search, nicknames);
        self.search = search;
        self.removed = 0;
        self.pages.clear();
        self.asked.clear();
        self.ask(0, client);
    }

    fn ask(&mut self, page: usize, client: &Client) {
        if page == 0 {
            self.removed = 0;
        }
        let start = page * PAGE + self.removed;
        let id = find(
            client,
            self.room_id.clone(),
            self.search.clone(),
            self.nicknamed.clone(),
            start..start + PAGE,
        );
        self.asked.insert(id, page);
    }

    pub fn show(&mut self, range: Range<usize>, client: &Client) {
        if range.is_empty() || self.total == 0 {
            return;
        }
        let (first, last) = (range.start / PAGE, (range.end - 1) / PAGE);
        for page in missing(first..last + 1, &self.pages, &self.asked) {
            self.ask(page, client);
        }
        if self.pages.len() > KEPT_PAGES {
            self.pages
                .retain(|page, _| page.abs_diff(first) < KEPT_PAGES / 2);
        }
    }

    pub fn loaded(
        &mut self,
        id: u64,
        total: usize,
        members: Vec<ServerMember>,
        nicknames: &NicknameMap,
    ) -> bool {
        let Some(page) = self.asked.remove(&id) else {
            return false;
        };
        self.total = total.saturating_sub(self.removed);
        let rows = members
            .into_iter()
            .map(|member| MemberRow::new(member, nicknames))
            .collect();
        self.pages.insert(page, rows);
        true
    }

    pub fn total(&self) -> usize {
        self.total
    }

    pub fn get(&self, position: usize) -> Option<&MemberRow> {
        self.pages.get(&(position / PAGE))?.get(position % PAGE)
    }

    pub fn rows(&self) -> impl Iterator<Item = &MemberRow> {
        self.pages.values().flatten()
    }

    pub fn first(&self) -> impl Iterator<Item = &MemberRow> {
        self.pages.get(&0).into_iter().flatten()
    }

    pub fn take(&mut self, user_id: &str) -> Option<MemberRow> {
        let (page, index) = self.pages.iter().find_map(|(page, rows)| {
            let index = rows.iter().position(|row| **row.user() == *user_id)?;
            Some((*page, index))
        })?;
        let row = self.pages.get_mut(&page)?.remove(index);
        self.removed += 1;
        self.total = self.total.saturating_sub(1);
        let mut last = page;
        while let Some(next) = self
            .pages
            .get_mut(&(last + 1))
            .filter(|next| !next.is_empty())
        {
            let moved = next.remove(0);
            self.pages.entry(last).or_default().push(moved);
            last += 1;
        }
        if last > 0 && (last + 1) * PAGE <= self.total {
            self.pages.remove(&last);
        }
        Some(row)
    }
}

fn missing(
    wanted: Range<usize>,
    pages: &FxHashMap<usize, Vec<MemberRow>>,
    asked: &FxHashMap<u64, usize>,
) -> Vec<usize> {
    wanted
        .filter(|page| !pages.contains_key(page) && !asked.values().any(|other| other == page))
        .collect()
}

#[cfg(test)]
mod tests {
    use kova_core::Membership;

    use super::*;

    fn pages(total: usize) -> MemberPages {
        let mut pages = MemberPages::new("!room".into(), total);
        for page in 0..total.div_ceil(PAGE) {
            let rows = (page * PAGE..total.min((page + 1) * PAGE)).map(|index| {
                MemberRow::new(
                    ServerMember {
                        user_id: format!("@{index}:x").into(),
                        name: index.to_string().into(),
                        avatar: None,
                        power_level: 0,
                        membership: Membership::Joined,
                        reason: None,
                        changed_by: None,
                    },
                    &NicknameMap::default(),
                )
            });
            pages.pages.insert(page, rows.collect());
        }
        pages
    }

    #[test]
    fn taking_somebody_out_moves_everybody_below_up() {
        let mut pages = pages(120);
        assert!(pages.take("@10:x").is_some());
        assert_eq!(pages.total(), 119);
        let at = |pages: &MemberPages, position| pages.get(position).map(|row| row.user().clone());
        assert_eq!(at(&pages, 9).as_deref(), Some("@9:x"));
        assert_eq!(at(&pages, 10).as_deref(), Some("@11:x"));
        assert_eq!(at(&pages, 49).as_deref(), Some("@50:x"));
        assert_eq!(at(&pages, 118).as_deref(), Some("@119:x"));
        assert!(pages.take("@10:x").is_none());
    }

    #[test]
    fn a_page_cut_short_is_asked_for_again() {
        let mut pages = pages(150);
        pages.pages.remove(&2);
        pages.take("@60:x");
        assert!(pages.get(60).is_none());
        assert_eq!(missing(0..3, &pages.pages, &pages.asked), [1, 2]);
    }
}
