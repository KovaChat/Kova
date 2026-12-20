use std::{ops::Range, sync::Arc};

use gpui::{Context, Entity, Focusable, Pixels, Point, SharedString, Subscription, Window};
use kova_core::{Client, Membership, Moderation, NicknameMap, Role, Roles, ServerMember};

use crate::{avatar::Avatar, input::TextInput, people};

use super::{
    super::{ChatView, members::MemberPages},
    panel::panel,
    text_input,
};

const THOUSANDS: usize = 3;

pub struct MemberRow {
    pub member: ServerMember,
    avatar: Avatar,
    name: SharedString,
    pub user_id: SharedString,
    pub search: String,
}

impl MemberRow {
    pub fn new(member: ServerMember, nicknames: &NicknameMap) -> Self {
        let nickname = nicknames.get(&member.user_id);
        Self {
            avatar: Avatar::new(&member.user_id, member.avatar.clone()),
            name: member.name.clone().into(),
            user_id: member.user_id.clone().into(),
            search: format!(
                "{} {} {}",
                member.name.to_lowercase(),
                member.user_id.to_lowercase(),
                nickname.map_or_else(String::new, |nickname| nickname.to_lowercase())
            ),
            member,
        }
    }

    pub fn user(&self) -> &Arc<str> {
        &self.member.user_id
    }

    pub fn name(&self) -> &SharedString {
        &self.name
    }

    pub fn avatar(&self) -> &Avatar {
        &self.avatar
    }

    pub fn level(&self) -> i64 {
        self.member.power_level
    }
}

pub struct RoleMenu {
    pub user_id: Arc<str>,
    pub level: i64,
    pub own: bool,
    pub position: Point<Pixels>,
}

pub struct Directory {
    pub rows: Vec<MemberRow>,
    pub joined: Vec<usize>,
    pub banned: Vec<usize>,
    pub invited: Vec<usize>,
    total_joined: usize,
    crowd: usize,
    plain: Option<MemberPages>,
    pub loading: bool,
    pub count: SharedString,
    pub search: Entity<TextInput>,
    query: String,
    pub filter: Option<Role>,
    pub menu: Option<RoleMenu>,
    _subscription: Subscription,
}

impl Directory {
    pub fn new(window: &mut Window, cx: &mut Context<ChatView>) -> Self {
        let search = text_input("Search by name or user ID", false, window, cx);
        let subscription = cx.observe(&search, |this, search, cx| {
            let query = search.read(cx).text().trim().to_lowercase();
            let client = this.client.clone();
            if let Some(panel) = panel(this).filter(|panel| panel.directory.query != query) {
                panel.directory.search_for(query, &people::map(cx), &client);
            }
            cx.notify();
        });
        Self {
            rows: Vec::new(),
            joined: Vec::new(),
            banned: Vec::new(),
            invited: Vec::new(),
            total_joined: 0,
            crowd: 0,
            plain: None,
            loading: true,
            count: "Loading members".into(),
            search,
            query: String::new(),
            filter: None,
            menu: None,
            _subscription: subscription,
        }
    }

    fn search_for(&mut self, query: String, nicknames: &NicknameMap, client: &Client) {
        if let Some(plain) = &mut self.plain {
            plain.search(query.clone(), nicknames, client);
            let before = self.rows.len();
            self.rows
                .retain(|row| row.member.membership != Membership::Joined || row.level() > 0);
            self.crowd += before - self.rows.len();
        }
        self.query = query;
        self.refilter();
    }

    pub fn crowd(
        &mut self,
        room_id: &Arc<str>,
        joined: usize,
        nicknames: &NicknameMap,
        client: &Client,
    ) {
        self.crowd = joined.saturating_sub(self.members().count());
        self.plain = (self.crowd > 0).then(|| MemberPages::new(room_id.clone(), self.crowd));
        if let Some(plain) = &mut self.plain {
            plain.search(self.query.clone(), nicknames, client);
        }
        self.refilter();
    }

    pub fn page_loaded(
        &mut self,
        id: u64,
        total: usize,
        members: Vec<ServerMember>,
        nicknames: &NicknameMap,
    ) {
        if let Some(plain) = &mut self.plain
            && plain.loaded(id, total, members, nicknames)
        {
            self.refilter();
        }
    }

    pub fn append(
        &mut self,
        members: Vec<ServerMember>,
        first: bool,
        done: bool,
        nicknames: &NicknameMap,
    ) {
        if first {
            self.rows.clear();
            self.plain = None;
            self.crowd = 0;
        }
        self.rows.extend(
            members
                .into_iter()
                .map(|member| MemberRow::new(member, nicknames)),
        );
        self.loading = !done;
        self.refilter();
    }

    pub fn replace(
        &mut self,
        membership: Membership,
        people: Vec<ServerMember>,
        nicknames: &NicknameMap,
    ) {
        self.rows.retain(|row| row.member.membership != membership);
        self.rows.extend(
            people
                .into_iter()
                .map(|member| MemberRow::new(member, nicknames)),
        );
        self.refilter();
    }

    pub fn accepted(&mut self, user_id: &str) {
        if let Some(row) = self.find(user_id) {
            row.member.membership = Membership::Invited;
        }
        self.refilter();
    }

    fn take_plain(&mut self, user_id: &str) {
        if let Some(row) = self.plain.as_mut().and_then(|plain| plain.take(user_id)) {
            self.rows.push(row);
            self.crowd = self.crowd.saturating_sub(1);
        }
    }

    pub fn set_level(&mut self, user_id: &str, level: i64) {
        self.take_plain(user_id);
        if let Some(row) = self.find(user_id) {
            row.member.power_level = level;
        }
        self.rows.sort_by_cached_key(|row| {
            (
                std::cmp::Reverse(row.member.power_level),
                row.member.name.to_lowercase(),
            )
        });
    }

    pub fn moderated(&mut self, user_id: &str, moderation: Moderation, reason: Option<Arc<str>>) {
        self.take_plain(user_id);
        match moderation {
            Moderation::Ban => {
                if let Some(row) = self.find(user_id) {
                    row.member.membership = Membership::Banned;
                    row.member.reason = reason;
                }
            }
            Moderation::Kick | Moderation::Unban => {
                self.rows.retain(|row| &*row.member.user_id != user_id);
            }
        }
    }

    fn find(&mut self, user_id: &str) -> Option<&mut MemberRow> {
        self.rows
            .iter_mut()
            .find(|row| &*row.member.user_id == user_id)
    }

    fn members(&self) -> impl Iterator<Item = &MemberRow> {
        self.rows
            .iter()
            .filter(|row| row.member.membership == Membership::Joined)
    }

    pub fn with_level(&self, level: i64) -> impl Iterator<Item = &MemberRow> {
        let plain = self
            .plain
            .iter()
            .filter(move |_| level == Role::Member.level());
        self.members()
            .filter(move |row| same_role(row.member.power_level, level))
            .chain(plain.flat_map(MemberPages::first))
    }

    pub fn level_count(&self, level: i64) -> usize {
        let plain = if level == Role::Member.level() {
            self.crowd
        } else {
            0
        };
        let local = self
            .members()
            .filter(|row| same_role(row.level(), level))
            .count();
        local + plain
    }

    pub fn matching(&self) -> impl Iterator<Item = &MemberRow> {
        self.members()
            .filter(|row| self.query.is_empty() || row.search.contains(&self.query))
            .chain(self.plain.iter().flat_map(MemberPages::first))
    }

    pub fn joined_count(&self) -> usize {
        self.joined.len() + self.shown_plain().map_or(0, MemberPages::total)
    }

    pub fn joined_row(&self, position: usize) -> Option<&MemberRow> {
        match self.joined.get(position) {
            Some(index) => self.rows.get(*index),
            None => self.shown_plain()?.get(position - self.joined.len()),
        }
    }

    fn shown_plain(&self) -> Option<&MemberPages> {
        self.plain
            .as_ref()
            .filter(|_| matches(self.filter, Role::Member.level()))
    }

    pub fn show(&mut self, range: &Range<usize>, client: &Client) {
        let local = self.joined.len();
        if self.shown_plain().is_some()
            && let Some(plain) = &mut self.plain
        {
            plain.show(
                range.start.saturating_sub(local)..range.end.saturating_sub(local),
                client,
            );
        }
    }

    pub fn summary(&self) -> SharedString {
        self.count.clone()
    }

    pub fn search_input(&self) -> &Entity<TextInput> {
        &self.search
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<ChatView>) {
        let focus = self.search.focus_handle(cx);
        window.focus(&focus, cx);
    }

    pub fn close_menu(&mut self) {
        self.menu = None;
    }

    pub fn refilter(&mut self) {
        let query = self.query.as_str();
        let filter = self.filter;
        self.joined.clear();
        self.banned.clear();
        self.invited.clear();
        self.total_joined = self.crowd;
        let mut asking = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            let joined = row.member.membership == Membership::Joined;
            self.total_joined += usize::from(joined);
            if !query.is_empty() && !row.search.contains(query) {
                continue;
            }
            match row.member.membership {
                Membership::Joined if matches(filter, row.member.power_level) => {
                    self.joined.push(index)
                }
                Membership::Joined => {}
                Membership::Knocking => asking.push(index),
                Membership::Banned => self.banned.push(index),
                Membership::Invited => self.invited.push(index),
            }
        }
        self.invited.splice(0..0, asking);
        self.count = if self.loading && self.rows.is_empty() {
            "Loading members".into()
        } else {
            count_label(self.joined_count(), self.total_joined, self.loading).into()
        };
    }
}

fn same_role(level: i64, role: i64) -> bool {
    Role::for_level(level) == Role::for_level(role)
}

fn matches(filter: Option<Role>, level: i64) -> bool {
    match filter {
        None => true,
        Some(Role::Custom(wanted)) => level == wanted,
        Some(role) => Role::for_level(level) == role,
    }
}

pub fn group_digits(value: usize) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / THOUSANDS);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(THOUSANDS) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn count_label(shown: usize, total: usize, loading: bool) -> String {
    let noun = if total == 1 { "member" } else { "members" };
    let base = if shown == total {
        format!("{} {noun}", group_digits(total))
    } else {
        format!("{} of {} {noun}", group_digits(shown), group_digits(total))
    };
    if loading {
        format!("{base}, still loading")
    } else {
        base
    }
}

pub fn role_name(level: i64, roles: Option<&Roles>) -> SharedString {
    let custom = roles.and_then(|roles| roles.custom.iter().find(|role| role.level == level));
    match (custom, Role::for_level(level)) {
        (Some(role), _) => role.name.clone().into(),
        (None, Role::Admin) => "Admin".into(),
        (None, Role::Moderator) => "Moderator".into(),
        (None, Role::Member) => "Member".into(),
        (None, Role::Custom(level)) => format!("Level {level}").into(),
    }
}

pub fn role_options(roles: Option<&Roles>) -> Vec<(i64, SharedString)> {
    let mut options: Vec<(i64, SharedString)> = [Role::Admin, Role::Moderator]
        .iter()
        .map(|role| (role.level(), role_name(role.level(), None)))
        .collect();
    if let Some(roles) = roles {
        options.extend(
            roles
                .custom
                .iter()
                .map(|role| (role.level, SharedString::from(role.name.clone()))),
        );
    }
    options.push((Role::Member.level(), role_name(Role::Member.level(), None)));
    options.sort_by_key(|option| std::cmp::Reverse(option.0));
    options.dedup_by_key(|option| option.0);
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_group_thousands() {
        assert_eq!(group_digits(0), "0");
        assert_eq!(group_digits(999), "999");
        assert_eq!(group_digits(1234), "1,234");
        assert_eq!(group_digits(1_234_567), "1,234,567");
        assert_eq!(count_label(1234, 1234, false), "1,234 members");
        assert_eq!(count_label(1, 1, false), "1 member");
        assert_eq!(
            count_label(12, 1234, true),
            "12 of 1,234 members, still loading"
        );
    }

    #[test]
    fn role_filters_match_exact_custom_levels() {
        assert!(matches(None, 25));
        assert!(matches(Some(Role::Admin), i64::MAX));
        assert!(matches(Some(Role::Custom(25)), 25));
        assert!(!matches(Some(Role::Custom(25)), 26));
        assert!(!matches(Some(Role::Moderator), 25));
    }
}
