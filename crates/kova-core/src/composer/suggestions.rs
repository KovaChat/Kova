use std::{ops::Range, sync::Arc};

use crate::{MediaRef, Member, Mention, NicknameMap, RoomSummary, SpaceSummary};

use super::SUGGESTION_LIMIT;

const MAX_QUERY: usize = 64;
const ROOM_KEYWORD: &str = "room";
const USER_SIGIL: char = '@';
const ROOM_SIGIL: char = '#';

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub mention: Mention,
    pub label: Arc<str>,
    pub detail: Arc<str>,
    pub id: Option<Arc<str>>,
    pub avatar: Option<MediaRef>,
}

pub fn mention_query(text: &str, cursor: usize) -> Option<(Range<usize>, char, &str)> {
    let before = text.get(..cursor)?;
    let start = before.rfind([USER_SIGIL, ROOM_SIGIL])?;
    let sigil = before[start..].chars().next()?;
    let query = &before[start + sigil.len_utf8()..];
    let opens = before[..start]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    (opens && query.len() <= MAX_QUERY && !query.contains(char::is_whitespace)).then_some((
        start..cursor,
        sigil,
        query,
    ))
}

fn rank(candidate: &str, query: &str) -> Option<u8> {
    if candidate == query {
        Some(0)
    } else if candidate.starts_with(query) {
        Some(1)
    } else if candidate
        .split(|character: char| !character.is_alphanumeric())
        .skip(1)
        .any(|word| word.starts_with(query))
    {
        Some(2)
    } else if candidate.contains(query) {
        Some(3)
    } else {
        None
    }
}

fn best_rank<'a>(fields: impl Iterator<Item = &'a str>, query: &str) -> Option<(u8, usize)> {
    fields
        .filter_map(|field| {
            let rank = rank(&field.to_lowercase(), query)?;
            let length = if query.is_empty() { 0 } else { field.len() };
            Some((rank, length))
        })
        .min()
}

pub fn suggest_people<'a>(
    query: &str,
    members: impl IntoIterator<Item = &'a Member>,
    own_user: &str,
    nicknames: &NicknameMap,
    can_mention_room: bool,
) -> Vec<Suggestion> {
    let mut found: Vec<((u8, usize, usize), Suggestion)> = Vec::new();
    for (order, member) in members.into_iter().enumerate() {
        if &*member.user_id == own_user {
            continue;
        }
        let nickname = nicknames.get(&member.user_id);
        let localpart = member.user_id.trim_start_matches(USER_SIGIL);
        let fields = nickname
            .map(|nickname| &**nickname)
            .into_iter()
            .chain([&*member.name, localpart]);
        if let Some((rank, length)) = best_rank(fields, query) {
            found.push((
                (rank, length, order),
                Suggestion {
                    mention: Mention::User {
                        user_id: member.user_id.clone(),
                        name: member.name.clone(),
                    },
                    label: nickname.unwrap_or(&member.name).clone(),
                    detail: member.user_id.clone(),
                    id: Some(member.user_id.clone()),
                    avatar: member.avatar.clone(),
                },
            ));
        }
    }
    if can_mention_room && let Some(rank) = rank(ROOM_KEYWORD, query) {
        let length = if query.is_empty() {
            0
        } else {
            ROOM_KEYWORD.len()
        };
        found.push((
            (rank, length, usize::MAX),
            Suggestion {
                mention: Mention::Room,
                label: Mention::Room.text().into(),
                detail: "Notify everyone in this room".into(),
                id: None,
                avatar: None,
            },
        ));
    }
    finish(found)
}

fn room_detail(room: &RoomSummary, rooms: &[RoomSummary], spaces: &[SpaceSummary]) -> Arc<str> {
    let shared = rooms
        .iter()
        .any(|other| other.id != room.id && !other.is_space && other.name == room.name);
    if !shared {
        return room.topic.clone();
    }
    let space = spaces
        .iter()
        .find(|space| space.rooms.contains(&room.id))
        .map(|space| &space.name);
    space.or(room.address.as_ref()).unwrap_or(&room.id).clone()
}

pub fn suggest_rooms(
    query: &str,
    rooms: &[RoomSummary],
    spaces: &[SpaceSummary],
    current: Option<&str>,
) -> Vec<Suggestion> {
    let mut found: Vec<((u8, usize, usize), Suggestion)> = Vec::new();
    for (order, room) in rooms.iter().enumerate() {
        if room.is_space || room.is_direct || room.invited {
            continue;
        }
        if let Some((rank, length)) = best_rank([&*room.name].into_iter(), query) {
            let order = if current == Some(&*room.id) {
                0
            } else {
                order + 1
            };
            found.push((
                (rank, length, order),
                Suggestion {
                    mention: Mention::RoomLink {
                        room_id: room.id.clone(),
                        name: room.name.clone(),
                    },
                    label: format!("{ROOM_SIGIL}{}", room.name).into(),
                    detail: room_detail(room, rooms, spaces),
                    id: Some(room.id.clone()),
                    avatar: room.avatar.clone(),
                },
            ));
        }
    }
    finish(found)
}

fn finish(mut found: Vec<((u8, usize, usize), Suggestion)>) -> Vec<Suggestion> {
    found.sort_unstable_by_key(|(key, _)| *key);
    found
        .into_iter()
        .take(SUGGESTION_LIMIT)
        .map(|(_, item)| item)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(user_id: &str, name: &str) -> Member {
        Member {
            user_id: user_id.into(),
            name: name.into(),
            avatar: None,
            power_level: 0,
            can_kick: false,
            can_ban: false,
        }
    }

    fn labels(items: &[Suggestion]) -> Vec<&str> {
        items.iter().map(|item| &*item.label).collect()
    }

    #[test]
    fn queries_open_after_whitespace_and_stop_at_spaces() {
        assert_eq!(mention_query("hi @al", 6), Some((3..6, '@', "al")));
        assert_eq!(mention_query("@", 1), Some((0..1, '@', "")));
        assert_eq!(mention_query("see #gen", 8), Some((4..8, '#', "gen")));
        assert_eq!(mention_query("mail a@b", 8), None);
        assert_eq!(mention_query("@alice hi", 9), None);
        assert_eq!(mention_query("# title", 7), None);
    }

    #[test]
    fn people_rank_by_match_quality_across_names_nicknames_and_ids() {
        let members = [
            member("@me:localhost", "Me"),
            member("@carol:localhost", "Alicia Keys"),
            member("@alice:localhost", "Alice"),
            member("@bob:localhost", "Bob"),
            member("@dave:localhost", "Dave Malice"),
        ];
        let mut nicknames = NicknameMap::default();
        nicknames.insert("@bob:localhost".into(), "Ally".into());
        let found = suggest_people("ali", &members, "@me:localhost", &nicknames, false);
        assert_eq!(labels(&found), vec!["Alice", "Alicia Keys", "Dave Malice"]);
        let found = suggest_people("al", &members, "@me:localhost", &nicknames, false);
        assert_eq!(labels(&found)[0], "Ally");
        let found = suggest_people("bob:loc", &members, "@me:localhost", &nicknames, false);
        assert_eq!(labels(&found), vec!["Ally"]);
        assert!(matches!(
            &found[0].mention,
            Mention::User { name, .. } if &**name == "Bob"
        ));
        assert!(suggest_people("me", &members, "@me:localhost", &nicknames, false).is_empty());
    }

    #[test]
    fn the_whole_room_needs_permission_and_comes_after_people() {
        let members = [member("@rob:localhost", "Rob")];
        let nicknames = NicknameMap::default();
        let found = suggest_people("ro", &members, "@me:localhost", &nicknames, true);
        assert_eq!(labels(&found), vec!["Rob", "@room"]);
        let found = suggest_people("ro", &members, "@me:localhost", &nicknames, false);
        assert_eq!(labels(&found), vec!["Rob"]);
        let found = suggest_people("", &members, "@me:localhost", &nicknames, true);
        assert_eq!(labels(&found), vec!["Rob", "@room"]);
    }
}
