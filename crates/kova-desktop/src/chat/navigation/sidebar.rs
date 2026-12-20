use gpui::SharedString;
use kova_core::{Channel, ChannelKind, NotificationRules, RoomPlace, RoomSummary};
use rustc_hash::FxHashMap;

use crate::avatar::Avatar;

use super::home::push_placed;
use super::{RoomRow, SidebarRow};

const TEXT_ROOMS: &str = "Text";
const VOICE_ROOMS: &str = "Voice";
const ASKED: &str = "Asked";
const UNREAD_DOT: &str = "\u{2022}";

pub fn space_sidebar(
    channels: &[Channel],
    by_id: &FxHashMap<&str, &RoomSummary>,
    show_unjoined: bool,
    rules: &NotificationRules,
) -> Vec<SidebarRow> {
    let mut sidebar = Vec::with_capacity(channels.len() + 2);
    let joined: Vec<&RoomSummary> = channels
        .iter()
        .filter_map(|channel| by_id.get(&*channel.id).copied())
        .collect();
    push_placed(&mut sidebar, &joined, RoomPlace::Favourite, rules);
    let loose = channels
        .iter()
        .position(|channel| channel.kind == ChannelKind::Category)
        .unwrap_or(channels.len());
    let (loose, grouped) = channels.split_at(loose);
    for (title, voice) in [(TEXT_ROOMS, false), (VOICE_ROOMS, true)] {
        let start = sidebar.len();
        for channel in loose.iter().filter(|channel| channel.is_voice == voice) {
            push_channel(&mut sidebar, channel, by_id, show_unjoined, rules);
        }
        if sidebar.len() > start {
            sidebar.insert(start, SidebarRow::Header(title.into()));
        }
    }
    for channel in grouped {
        if channel.kind == ChannelKind::Category {
            sidebar.push(SidebarRow::Category {
                id: channel.id.clone(),
                name: channel.name.clone().into(),
                depth: channel.depth,
            });
        } else {
            push_channel(&mut sidebar, channel, by_id, show_unjoined, rules);
        }
    }
    push_placed(&mut sidebar, &joined, RoomPlace::LowPriority, rules);
    sidebar
}

pub fn hide_muted(sidebar: &mut Vec<SidebarRow>) {
    let mut hiding = false;
    sidebar.retain(|row| {
        match row {
            SidebarRow::Room(room) => hiding = room.muted,
            SidebarRow::CallMember { .. } => {}
            _ => hiding = false,
        }
        !hiding
    });
    let empty: Vec<bool> = sidebar
        .iter()
        .enumerate()
        .map(|(index, row)| {
            matches!(row, SidebarRow::Header(_))
                && !matches!(sidebar.get(index + 1), Some(SidebarRow::Room(_)))
        })
        .collect();
    let mut empty = empty.into_iter();
    sidebar.retain(|_| !empty.next().unwrap_or(false));
}

fn push_channel(
    sidebar: &mut Vec<SidebarRow>,
    channel: &Channel,
    by_id: &FxHashMap<&str, &RoomSummary>,
    show_unjoined: bool,
    rules: &NotificationRules,
) {
    let level = channel.depth.saturating_sub(1);
    match by_id.get(&*channel.id) {
        Some(room) if room.place != RoomPlace::Normal => {}
        Some(room)
            if room
                .replaced_by
                .as_deref()
                .is_some_and(|id| by_id.contains_key(id)) => {}
        Some(room) => push_room(sidebar, room, level, rules),
        None if !show_unjoined => {}
        None => sidebar.push(SidebarRow::Room(RoomRow {
            id: channel.id.clone(),
            name: channel.name.clone().into(),
            direct: false,
            joined: false,
            invited: false,
            unread: false,
            mentions: 0,
            muted: false,
            voice: channel.is_voice,
            live: false,
            note: SharedString::default(),
            avatar: None,
            direct_user: None,
            level,
        })),
    }
}

pub(super) fn push_room(
    sidebar: &mut Vec<SidebarRow>,
    room: &RoomSummary,
    level: u8,
    rules: &NotificationRules,
) {
    sidebar.push(SidebarRow::Room(RoomRow {
        level,
        ..room_row(room, rules.is_muted(&room.id))
    }));
    sidebar.extend(
        room.call_members
            .iter()
            .map(|member| SidebarRow::CallMember {
                room_id: room.id.clone(),
                user_id: member.user_id.clone(),
                name: member.name.clone().into(),
                avatar: Avatar::new(&member.user_id, member.avatar.clone()),
                level,
            }),
    );
}

pub fn room_row(room: &RoomSummary, muted: bool) -> RoomRow {
    let note = match (
        room.knocked,
        room.call_members.len(),
        room.unread_mentions,
        room.unread_messages,
    ) {
        (true, ..) => ASKED.to_owned(),
        (_, people @ 1.., _, _) => people.to_string(),
        (_, _, mentions @ 1.., _) if !muted => format!("@{mentions}"),
        (_, _, _, 1..) if !muted && room.unread_is_estimate => UNREAD_DOT.to_owned(),
        (_, _, _, messages @ 1..) if !muted => messages.to_string(),
        _ if room.marked_unread => UNREAD_DOT.to_owned(),
        _ => String::new(),
    };
    RoomRow {
        voice: room.is_voice,
        live: !room.call_members.is_empty(),
        note: note.into(),
        id: room.id.clone(),
        name: room.name.clone().into(),
        direct: room.is_direct,
        joined: !room.invited && !room.knocked,
        invited: room.invited,
        unread: room.marked_unread || !muted && room.unread_messages > 0,
        mentions: if muted { 0 } else { room.unread_mentions },
        muted,
        avatar: room_avatar(room),
        direct_user: room.direct_user.clone(),
        level: 0,
    }
}

pub fn room_avatar(room: &RoomSummary) -> Option<Avatar> {
    if room.is_direct {
        Some(Avatar::new(
            room.direct_user.as_ref().unwrap_or(&room.id),
            room.avatar.clone(),
        ))
    } else {
        room.avatar.as_ref().map(|media| match room.is_space {
            true => Avatar::space(&room.name, Some(media.clone())),
            false => Avatar::new(&room.id, Some(media.clone())),
        })
    }
}

#[cfg(test)]
mod tests {
    use kova_core::CallMember;

    use super::{
        super::{
            Navigation, RailPlace, SpaceNames,
            tests::{room, room_ids},
        },
        *,
    };

    #[test]
    fn space_sidebar_marks_channels_not_joined_yet() {
        let rooms = [room("general", false, false, 0)];
        let channels = [
            Channel {
                id: "general".into(),
                name: "general".into(),
                kind: ChannelKind::Room,
                is_voice: false,
                parent: "space".into(),
                depth: 0,
            },
            Channel {
                id: "voice".into(),
                name: "Voice".into(),
                kind: ChannelKind::Category,
                is_voice: false,
                parent: "space".into(),
                depth: 0,
            },
            Channel {
                id: "lounge".into(),
                name: "lounge".into(),
                kind: ChannelKind::Room,
                is_voice: false,
                parent: "space".into(),
                depth: 0,
            },
        ];
        let space = RailPlace::Space("space".into());
        let navigation = Navigation::build(
            &rooms,
            &[],
            &channels,
            &space,
            true,
            &NotificationRules::default(),
            &SpaceNames::default(),
        );
        let joined: Vec<bool> = navigation
            .sidebar
            .iter()
            .filter_map(|row| match row {
                SidebarRow::Room(room) => Some(room.joined),
                _ => None,
            })
            .collect();
        assert_eq!(joined, vec![true, false]);
    }

    #[test]
    fn rooms_sit_at_the_level_of_their_category() {
        let channel = |id: &str, kind, depth| Channel {
            id: id.into(),
            name: id.into(),
            kind,
            is_voice: false,
            parent: "space".into(),
            depth,
        };
        let channels = [
            channel("general", ChannelKind::Room, 0),
            channel("Projects", ChannelKind::Category, 0),
            channel("plans", ChannelKind::Room, 1),
            channel("Rust", ChannelKind::Category, 1),
            channel("help", ChannelKind::Room, 2),
        ];
        let sidebar = space_sidebar(
            &channels,
            &FxHashMap::default(),
            true,
            &NotificationRules::default(),
        );
        let levels: Vec<u8> = sidebar
            .iter()
            .filter_map(|row| match row {
                SidebarRow::Category { depth, .. } => Some(*depth),
                SidebarRow::Room(room) => Some(room.level),
                _ => None,
            })
            .collect();
        assert_eq!(levels, [0, 0, 0, 1, 1]);
    }

    #[test]
    fn call_members_follow_their_room() {
        let mut voice = room("voice", false, false, 0);
        voice.call_members = vec![CallMember {
            user_id: "@bob:localhost".into(),
            name: "Bob".into(),
            avatar: None,
        }];
        let rooms = [voice, room("text", false, false, 0)];
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Rooms,
            true,
            &NotificationRules::default(),
            &SpaceNames::default(),
        );
        assert_eq!(
            room_ids(&navigation.sidebar),
            vec!["voice", "@bob:localhost", "text"]
        );
    }

    #[test]
    fn a_space_without_joined_rooms_shows_its_rooms_and_a_hint() {
        let channels = [
            Channel {
                id: "general".into(),
                name: "general".into(),
                kind: ChannelKind::Room,
                is_voice: false,
                parent: "space".into(),
                depth: 0,
            },
            Channel {
                id: "lounge".into(),
                name: "lounge".into(),
                kind: ChannelKind::Room,
                is_voice: false,
                parent: "space".into(),
                depth: 0,
            },
        ];
        let space = RailPlace::Space("space".into());
        let build = |rooms: &[RoomSummary]| {
            Navigation::build(
                rooms,
                &[],
                &channels,
                &space,
                false,
                &NotificationRules::default(),
                &SpaceNames::default(),
            )
        };
        let empty = build(&[]);
        assert!(empty.hint);
        assert_eq!(
            room_ids(&empty.sidebar),
            vec![TEXT_ROOMS, "general", "lounge"]
        );
        let joined = build(&[room("general", false, false, 0)]);
        assert!(!joined.hint);
        assert_eq!(room_ids(&joined.sidebar), vec![TEXT_ROOMS, "general"]);
    }

    #[test]
    fn hiding_muted_rooms_removes_their_people_and_empty_groups() {
        let mut lounge = room("lounge", false, false, 0);
        lounge.is_voice = true;
        lounge.call_members = vec![CallMember {
            user_id: "@bob:localhost".into(),
            name: "Bob".into(),
            avatar: None,
        }];
        let general = room("general", false, false, 0);
        let mut rules = NotificationRules::default();
        rules
            .rooms
            .insert("lounge".into(), kova_core::NotificationMode::Mute);
        let mut sidebar = vec![SidebarRow::Header(TEXT_ROOMS.into())];
        push_room(&mut sidebar, &general, 0, &rules);
        sidebar.push(SidebarRow::Header(VOICE_ROOMS.into()));
        push_room(&mut sidebar, &lounge, 0, &rules);
        hide_muted(&mut sidebar);
        assert_eq!(room_ids(&sidebar), vec![TEXT_ROOMS, "general"]);
    }

    #[test]
    fn rooms_outside_categories_split_into_text_and_voice() {
        let channel = |id: &str, kind| Channel {
            id: id.into(),
            name: id.into(),
            kind,
            is_voice: false,
            parent: "space".into(),
            depth: 0,
        };
        let channels = [
            Channel {
                is_voice: true,
                ..channel("lounge", ChannelKind::Room)
            },
            channel("general", ChannelKind::Room),
            channel("Projects", ChannelKind::Category),
            channel("rust", ChannelKind::Room),
        ];
        let mut lounge = room("lounge", false, false, 0);
        lounge.call_members = vec![CallMember {
            user_id: "@bob:localhost".into(),
            name: "Bob".into(),
            avatar: None,
        }];
        let rooms = [
            lounge,
            room("general", false, false, 0),
            room("rust", false, false, 0),
        ];
        let space = RailPlace::Space("space".into());
        let navigation = Navigation::build(
            &rooms,
            &[],
            &channels,
            &space,
            true,
            &NotificationRules::default(),
            &SpaceNames::default(),
        );
        assert_eq!(
            room_ids(&navigation.sidebar),
            vec![
                TEXT_ROOMS,
                "general",
                VOICE_ROOMS,
                "lounge",
                "@bob:localhost",
                "Projects",
                "rust"
            ]
        );
    }
}
