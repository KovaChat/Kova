use std::sync::Arc;

use gpui::SharedString;
use kova_core::{Member, PresenceInfo, Roles};
use rustc_hash::FxHashMap;

use crate::{
    avatar::Avatar,
    chat::server::{group_digits, role_name},
    profile::is_online,
};

pub struct Person {
    pub member: Member,
    pub name: SharedString,
    pub avatar: Avatar,
    search: String,
}

pub enum Row {
    Group(SharedString),
    Person(usize),
}

impl Person {
    pub fn new(member: Member) -> Self {
        Self {
            name: member.name.clone().into(),
            avatar: Avatar::new(&member.user_id, member.avatar.clone()),
            search: format!(
                "{}\n{}",
                member.name.to_lowercase(),
                member.user_id.to_lowercase()
            ),
            member,
        }
    }
}

pub fn group_label(title: &str, count: usize) -> SharedString {
    format!("{title} {}", group_digits(count)).into()
}

pub fn arrange(
    people: &[Person],
    presence: Option<&FxHashMap<Arc<str>, PresenceInfo>>,
    roles: Option<&Roles>,
    query: &str,
    nicknamed: &[Arc<str>],
) -> Vec<Row> {
    let found = |person: &Person| {
        query.is_empty()
            || person.search.contains(query)
            || nicknamed.contains(&person.member.user_id)
    };
    let mut groups: Vec<(SharedString, Vec<usize>)> = Vec::new();
    for (index, person) in people.iter().enumerate() {
        if !found(person) {
            continue;
        }
        let title = role_name(person.member.power_level, roles);
        match groups.last_mut() {
            Some((open, group)) if *open == title => group.push(index),
            _ => groups.push((title, vec![index])),
        }
    }
    let mut rows = Vec::with_capacity(people.len() + groups.len());
    for (title, mut group) in groups {
        if let Some(presence) = presence {
            group.sort_by_key(|index| !is_online(presence, &people[*index].member.user_id));
        }
        rows.push(Row::Group(group_label(&title, group.len())));
        rows.extend(group.into_iter().map(Row::Person));
    }
    rows
}

#[cfg(test)]
mod tests {
    use kova_core::{CustomRole, Presence};

    use super::*;

    fn people() -> Vec<Person> {
        [
            ("carol", 100),
            ("dave", 50),
            ("eve", 25),
            ("bob", 0),
            ("zoe", 0),
        ]
        .map(|(name, power_level)| {
            Person::new(Member {
                user_id: format!("@{name}:x").into(),
                name: name.into(),
                avatar: None,
                power_level,
                can_kick: false,
                can_ban: false,
            })
        })
        .into()
    }

    fn shown(people: &[Person], rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Group(title) => title.to_string(),
                Row::Person(index) => people[*index].name.to_string(),
            })
            .collect()
    }

    #[test]
    fn people_group_by_role_with_online_ones_first() {
        let people = people();
        let online = PresenceInfo {
            presence: Presence::Online,
            last_active_ms: None,
            status: None,
        };
        let presence = FxHashMap::from_iter([("@zoe:x".into(), online)]);
        let roles = Roles {
            custom: vec![CustomRole {
                name: "Helper".into(),
                level: 25,
            }],
            ..Roles::default()
        };
        let rows = arrange(&people, Some(&presence), Some(&roles), "", &[]);
        assert_eq!(
            shown(&people, &rows),
            [
                "Admin 1",
                "carol",
                "Moderator 1",
                "dave",
                "Helper 1",
                "eve",
                "Member 2",
                "zoe",
                "bob"
            ]
        );
    }

    #[test]
    fn the_search_matches_names_ids_and_nicknames() {
        let people = people();
        let find = |query, nicknamed: &[Arc<str>]| {
            shown(&people, &arrange(&people, None, None, query, nicknamed))
        };
        assert_eq!(find("bob", &[]), ["Member 1", "bob"]);
        assert_eq!(find("@dave:", &[]), ["Moderator 1", "dave"]);
        assert_eq!(find("bee", &["@zoe:x".into()]), ["Member 1", "zoe"]);
        assert!(find("nobody", &[]).is_empty());
    }
}
