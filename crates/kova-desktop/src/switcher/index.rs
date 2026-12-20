use std::{cmp::Reverse, sync::Arc};

use gpui::SharedString;
use kova_core::{NicknameMap, NotificationRules, Person, RoomSummary, SpaceSummary};
use rustc_hash::{FxHashMap, FxHashSet};

pub const MAX_RESULTS: usize = 50;
const PREFIX_TIER: u32 = 3;
const WORD_TIER: u32 = 2;
const SUBSTRING_TIER: u32 = 1;
const SUBSEQUENCE_TIER: u32 = 0;
const TIER_WEIGHT: u32 = 1000;
const MAX_LENGTH_PENALTY: u32 = TIER_WEIGHT - 1;
const WORD_SEPARATORS: [char; 8] = [' ', '-', '_', '.', ':', '@', '#', '/'];
const HOME: &str = "Home";
const SPACE: &str = "Space";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Channel,
    Direct,
    Server,
    Person,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    All,
    Channels,
    People,
    Servers,
}

impl Filter {
    fn accepts(self, kind: Kind) -> bool {
        match self {
            Self::All => true,
            Self::Channels => kind == Kind::Channel,
            Self::People => matches!(kind, Kind::Direct | Kind::Person),
            Self::Servers => kind == Kind::Server,
        }
    }
}

pub struct Entry {
    pub kind: Kind,
    pub id: Arc<str>,
    pub title: SharedString,
    pub detail: SharedString,
    pub count: SharedString,
    pub mentions: bool,
    keys: Vec<String>,
}

fn unread(room: &RoomSummary, rules: &NotificationRules) -> u32 {
    if rules.is_muted(&room.id) {
        0
    } else {
        room.unread_messages
    }
}

fn count(unread: u32, mentions: u32) -> (SharedString, bool) {
    match (mentions, unread) {
        (0, 0) => (SharedString::default(), false),
        (0, unread) => (unread.to_string().into(), false),
        (mentions, _) => (mentions.to_string().into(), true),
    }
}

pub fn rooms(
    rooms: &[RoomSummary],
    spaces: &[SpaceSummary],
    nicknames: &NicknameMap,
    rules: &NotificationRules,
) -> Vec<Entry> {
    let by_id: FxHashMap<&str, &RoomSummary> = rooms.iter().map(|room| (&*room.id, room)).collect();
    let mut servers: FxHashMap<&str, &Arc<str>> = FxHashMap::default();
    for space in spaces {
        for room in &space.rooms {
            servers.entry(room).or_insert(&space.name);
        }
    }
    let mut entries = Vec::with_capacity(rooms.len() + spaces.len());
    for room in rooms.iter().filter(|room| !room.is_space && !room.invited) {
        entries.push(if room.is_direct {
            direct(room, nicknames, rules)
        } else {
            let (count, mentions) = count(unread(room, rules), room.unread_mentions);
            Entry {
                kind: Kind::Channel,
                id: room.id.clone(),
                title: room.name.clone().into(),
                detail: servers
                    .get(&*room.id)
                    .map_or_else(|| HOME.into(), |server| (*server).into()),
                count,
                mentions,
                keys: vec![room.name.to_lowercase()],
            }
        });
    }
    for space in spaces {
        let (total, mentions) = space.rooms.iter().filter_map(|id| by_id.get(&**id)).fold(
            (0u32, 0u32),
            |(total, mentions), room| {
                (
                    total.saturating_add(unread(room, rules)),
                    mentions.saturating_add(room.unread_mentions),
                )
            },
        );
        let (count, mentions) = count(total, mentions);
        entries.push(Entry {
            kind: Kind::Server,
            id: space.id.clone(),
            title: space.name.clone().into(),
            detail: SPACE.into(),
            count,
            mentions,
            keys: vec![space.name.to_lowercase()],
        });
    }
    entries
}

fn direct(room: &RoomSummary, nicknames: &NicknameMap, rules: &NotificationRules) -> Entry {
    let user = room.direct_user.as_ref();
    let nickname = user.and_then(|user| nicknames.get(user));
    let mut keys = vec![room.name.to_lowercase()];
    keys.extend(nickname.map(|nickname| nickname.to_lowercase()));
    keys.extend(user.map(|user| user.to_lowercase()));
    let (count, mentions) = count(unread(room, rules), room.unread_mentions);
    Entry {
        kind: Kind::Direct,
        id: room.id.clone(),
        title: nickname.unwrap_or(&room.name).into(),
        detail: match (nickname, user) {
            (Some(_), _) | (None, None) => room.name.clone().into(),
            (None, Some(user)) => user.into(),
        },
        count,
        mentions,
        keys,
    }
}

pub fn direct_users(rooms: &[RoomSummary]) -> FxHashSet<Arc<str>> {
    rooms
        .iter()
        .filter(|room| room.is_direct && !room.invited)
        .filter_map(|room| room.direct_user.clone())
        .collect()
}

pub fn people(
    people: &[Person],
    skip: &FxHashSet<Arc<str>>,
    nicknames: &NicknameMap,
) -> Vec<Entry> {
    people
        .iter()
        .filter(|person| !skip.contains(&person.user_id))
        .map(|person| {
            let nickname = nicknames.get(&person.user_id);
            let mut keys = vec![person.name.to_lowercase(), person.user_id.to_lowercase()];
            keys.extend(nickname.map(|nickname| nickname.to_lowercase()));
            Entry {
                kind: Kind::Person,
                id: person.user_id.clone(),
                title: nickname.unwrap_or(&person.name).into(),
                detail: if nickname.is_some() {
                    person.name.clone().into()
                } else {
                    person.user_id.clone().into()
                },
                count: SharedString::default(),
                mentions: false,
                keys,
            }
        })
        .collect()
}

pub fn search(
    entries: &[Entry],
    query: &str,
    current: Option<&str>,
    recent: &[Arc<str>],
) -> Vec<usize> {
    let (filter, query) = parse(query);
    let mut ranked: Vec<(bool, Reverse<u32>, usize, usize)> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| filter.accepts(entry.kind))
        .filter_map(|(index, entry)| {
            let score = if query.is_empty() {
                0
            } else {
                entry
                    .keys
                    .iter()
                    .filter_map(|key| score(key, &query))
                    .max()?
            };
            let recency = recent
                .iter()
                .position(|id| *id == entry.id)
                .unwrap_or(recent.len());
            Some((current == Some(&*entry.id), Reverse(score), recency, index))
        })
        .collect();
    ranked.sort_unstable();
    ranked.truncate(MAX_RESULTS);
    ranked.into_iter().map(|(.., index)| index).collect()
}

fn parse(query: &str) -> (Filter, String) {
    let query = query.trim_start();
    let filter = match query.chars().next() {
        Some('#') => Filter::Channels,
        Some('@') => Filter::People,
        Some('*') => Filter::Servers,
        _ => Filter::All,
    };
    let rest = if filter == Filter::All {
        query
    } else {
        &query[1..]
    };
    (filter, rest.trim().to_lowercase())
}

pub fn people_term(query: &str) -> Option<String> {
    let (filter, term) = parse(query);
    filter.accepts(Kind::Person).then_some(term)
}

pub fn score(key: &str, query: &str) -> Option<u32> {
    let tier = if key.starts_with(query) {
        PREFIX_TIER
    } else if word_starts(key).any(|start| key[start..].starts_with(query)) {
        WORD_TIER
    } else if key.contains(query) {
        SUBSTRING_TIER
    } else if is_subsequence(key, query) {
        SUBSEQUENCE_TIER
    } else {
        return None;
    };
    let length = u32::try_from(key.len()).unwrap_or(u32::MAX);
    Some(tier * TIER_WEIGHT + MAX_LENGTH_PENALTY - length.min(MAX_LENGTH_PENALTY))
}

fn word_starts(key: &str) -> impl Iterator<Item = usize> + '_ {
    key.char_indices()
        .filter(|(_, character)| WORD_SEPARATORS.contains(character))
        .map(|(index, character)| index + character.len_utf8())
}

fn is_subsequence(key: &str, query: &str) -> bool {
    let mut characters = key.chars();
    query
        .chars()
        .all(|wanted| characters.any(|character| character == wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: &str, name: &str, direct_user: Option<&str>) -> RoomSummary {
        RoomSummary {
            id: id.into(),
            name: name.into(),
            is_direct: direct_user.is_some(),
            is_space: false,
            is_voice: false,
            encrypted: false,
            newcomers_read_history: false,
            unread_messages: 0,
            unread_mentions: 0,
            invited: false,
            invited_by: None,
            knocked: false,
            address: None,
            unread_is_estimate: false,
            marked_unread: false,
            place: kova_core::RoomPlace::Normal,
            replaced_by: None,
            replaces: None,
            server_notices: false,
            avatar: None,
            call_members: Vec::new(),
            direct_user: direct_user.map(Arc::from),
            topic: Arc::default(),
            joined_members: 0,
            parent_space: None,
            rights: None,
        }
    }

    fn titles(entries: &[Entry], results: &[usize]) -> Vec<String> {
        results
            .iter()
            .map(|index| entries[*index].title.to_string())
            .collect()
    }

    #[test]
    fn prefix_beats_word_start_beats_substring_beats_subsequence() {
        let prefix = score("general", "gen").unwrap();
        let word = score("off-topic general", "gen").unwrap();
        let substring = score("regenerate", "gen").unwrap();
        let subsequence = score("garden", "gdn").unwrap();
        assert!(prefix > word && word > substring && substring > subsequence);
        assert!(score("general", "xyz").is_none());
        assert!(score("gen", "general").is_none());
        assert!(score("gen", "gen").unwrap() > score("general", "gen").unwrap());
    }

    #[test]
    fn prefixes_filter_by_kind() {
        assert_eq!(parse("#Gen"), (Filter::Channels, "gen".into()));
        assert_eq!(parse(" @ bob"), (Filter::People, "bob".into()));
        assert_eq!(parse("*Work"), (Filter::Servers, "work".into()));
        assert_eq!(parse("Gen eral"), (Filter::All, "gen eral".into()));
        let spaces = vec![SpaceSummary {
            id: "!space".into(),
            name: "Bobcat Club".into(),
            avatar: None,
            rooms: vec!["!general".into()],
        }];
        let rooms = vec![
            room("!general", "bob-news", None),
            room("!dm", "Bob", Some("@bob:localhost")),
        ];
        let entries = super::rooms(
            &rooms,
            &spaces,
            &NicknameMap::default(),
            &NotificationRules::default(),
        );
        assert_eq!(entries[0].detail.as_ref(), "Bobcat Club");
        let found = |query: &str| titles(&entries, &search(&entries, query, None, &[]));
        assert_eq!(found("#bob"), ["bob-news"]);
        assert_eq!(found("@bob"), ["Bob"]);
        assert_eq!(found("*bob"), ["Bobcat Club"]);
        assert_eq!(found("bob").len(), 3);
    }

    #[test]
    fn nicknames_match_and_the_current_room_comes_last() {
        let mut nicknames = NicknameMap::default();
        nicknames.insert("@carol:localhost".into(), "Wizard".into());
        let rooms = vec![
            room("!a", "Carol", Some("@carol:localhost")),
            room("!b", "wizards", None),
        ];
        let mut entries = super::rooms(&rooms, &[], &nicknames, &NotificationRules::default());
        let people_list = vec![
            Person {
                user_id: "@carol:localhost".into(),
                name: "Carol".into(),
                avatar: None,
            },
            Person {
                user_id: "@dave:localhost".into(),
                name: "Dave".into(),
                avatar: None,
            },
        ];
        entries.extend(people(&people_list, &direct_users(&rooms), &nicknames));
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].title.as_ref(), "Wizard");
        assert_eq!(entries[0].detail.as_ref(), "Carol");
        let found = |query: &str, current: Option<&str>| {
            titles(&entries, &search(&entries, query, current, &[]))
        };
        assert_eq!(found("wiz", None), ["Wizard", "wizards"]);
        assert_eq!(found("wiz", Some("!a")), ["wizards", "Wizard"]);
        assert_eq!(found("dave", None), ["Dave"]);
        let recent: Vec<Arc<str>> = vec!["!b".into()];
        assert_eq!(
            titles(&entries, &search(&entries, "", Some("!a"), &recent)),
            ["wizards", "Dave", "Wizard"]
        );
    }
}
