use std::{cmp::Reverse, sync::Arc};

use gpui::SharedString;
use kova_core::{MediaRef, NicknameMap, Person, RoomSummary};
use rustc_hash::FxHashSet;

use crate::{avatar::Avatar, switcher::score};

const MAX_RESULTS: usize = 200;
const MIN_USER_ID_LENGTH: usize = 4;

pub struct Candidate {
    pub user_id: Arc<str>,
    pub name: SharedString,
    pub direct: bool,
    pub avatar: Avatar,
    pub keys: Vec<String>,
}

pub fn candidates(
    rooms: &[RoomSummary],
    people: &[Person],
    nicknames: &NicknameMap,
    own: &str,
) -> (Vec<Candidate>, usize) {
    let mut seen: FxHashSet<Arc<str>> = FxHashSet::default();
    seen.insert(own.into());
    let mut list = Vec::new();
    for room in rooms.iter().filter(|room| room.is_direct && !room.invited) {
        if let Some(user) = &room.direct_user
            && seen.insert(user.clone())
        {
            list.push(candidate(
                user,
                &room.name,
                room.avatar.clone(),
                true,
                nicknames,
            ));
        }
    }
    let direct_count = list.len();
    let mut others: Vec<&Person> = people
        .iter()
        .filter(|person| !seen.contains(&person.user_id))
        .collect();
    others.sort_by_cached_key(|person| person.name.to_lowercase());
    list.extend(others.into_iter().map(|person| {
        candidate(
            &person.user_id,
            &person.name,
            person.avatar.clone(),
            false,
            nicknames,
        )
    }));
    (list, direct_count)
}

pub fn candidate(
    user_id: &Arc<str>,
    name: &str,
    media: Option<MediaRef>,
    direct: bool,
    nicknames: &NicknameMap,
) -> Candidate {
    let nickname = nicknames.get(user_id);
    let mut keys = vec![name.to_lowercase(), user_id.to_lowercase()];
    keys.extend(nickname.map(|nickname| nickname.to_lowercase()));
    Candidate {
        user_id: user_id.clone(),
        name: nickname.map_or_else(
            || SharedString::from(name.to_string()),
            |nickname| SharedString::from(nickname.clone()),
        ),
        direct,
        avatar: Avatar::new(user_id, media),
        keys,
    }
}

pub fn filter(candidates: &[Candidate], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return (0..candidates.len().min(MAX_RESULTS)).collect();
    }
    let mut ranked: Vec<(bool, Reverse<u32>, usize)> = candidates
        .iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            let best = candidate
                .keys
                .iter()
                .filter_map(|key| score(key, &query))
                .max()?;
            Some((!candidate.direct, Reverse(best), index))
        })
        .collect();
    ranked.sort_unstable();
    ranked.truncate(MAX_RESULTS);
    ranked.into_iter().map(|(.., index)| index).collect()
}

pub fn raw_user_id(query: &str, candidates: &[Candidate]) -> Option<Arc<str>> {
    let query = query.trim();
    let (local, server) = query.strip_prefix('@')?.split_once(':')?;
    let valid = query.len() >= MIN_USER_ID_LENGTH
        && !local.is_empty()
        && !server.is_empty()
        && !query.contains(char::is_whitespace);
    let known = candidates
        .iter()
        .any(|candidate| candidate.user_id.eq_ignore_ascii_case(query));
    (valid && !known).then(|| query.into())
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
            joined_members: 2,
            parent_space: None,
            rights: None,
        }
    }

    fn person(user_id: &str, name: &str) -> Person {
        Person {
            user_id: user_id.into(),
            name: name.into(),
            avatar: None,
        }
    }

    fn ids(list: &[Candidate], results: &[usize]) -> Vec<String> {
        results
            .iter()
            .map(|index| list[*index].user_id.to_string())
            .collect()
    }

    #[test]
    fn direct_messages_come_first_in_recent_order_then_people_by_name() {
        let rooms = vec![
            room("!recent", "Zed", Some("@zed:hs")),
            room("!general", "general", None),
            room("!older", "Amy", Some("@amy:hs")),
            room("!again", "Zed", Some("@zed:hs")),
        ];
        let people = vec![
            person("@zed:hs", "Zed"),
            person("@me:hs", "Me"),
            person("@carl:hs", "carl"),
            person("@bea:hs", "Bea"),
        ];
        let mut nicknames = NicknameMap::default();
        nicknames.insert("@bea:hs".into(), "Boss".into());
        let (list, direct) = candidates(&rooms, &people, &nicknames, "@me:hs");
        assert_eq!(direct, 2);
        let all: Vec<&str> = list.iter().map(|person| &*person.user_id).collect();
        assert_eq!(all, ["@zed:hs", "@amy:hs", "@bea:hs", "@carl:hs"]);
        assert_eq!(list[2].name.as_ref(), "Boss");
    }

    #[test]
    fn typing_filters_by_name_nickname_or_id_and_keeps_direct_messages_first() {
        let rooms = vec![room("!dm", "Carla", Some("@carla:hs"))];
        let people = vec![person("@car:hs", "Car"), person("@dan:hs", "Dan")];
        let mut nicknames = NicknameMap::default();
        nicknames.insert("@dan:hs".into(), "Driver".into());
        let (list, _) = candidates(&rooms, &people, &nicknames, "@me:hs");
        assert_eq!(ids(&list, &filter(&list, "car")), ["@carla:hs", "@car:hs"]);
        assert_eq!(ids(&list, &filter(&list, "driv")), ["@dan:hs"]);
        assert_eq!(ids(&list, &filter(&list, "@dan:")), ["@dan:hs"]);
        assert!(filter(&list, "zzz").is_empty());
        assert_eq!(filter(&list, " ").len(), 3);
    }

    #[test]
    fn a_full_unknown_user_id_is_offered_as_a_raw_entry() {
        let (list, _) = candidates(
            &[],
            &[person("@dan:hs", "Dan")],
            &NicknameMap::default(),
            "@me:hs",
        );
        assert_eq!(
            raw_user_id(" @new:example.org ", &list).as_deref(),
            Some("@new:example.org")
        );
        assert_eq!(raw_user_id("@dan:hs", &list), None);
        assert_eq!(raw_user_id("@new", &list), None);
        assert_eq!(raw_user_id("new:example.org", &list), None);
        assert_eq!(raw_user_id("@a b:hs", &list), None);
    }
}
