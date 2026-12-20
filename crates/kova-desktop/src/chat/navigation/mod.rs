mod home;
mod sidebar;

use std::{
    mem::{Discriminant, discriminant},
    sync::Arc,
};

use gpui::SharedString;
use kova_core::{Channel, ChannelKind, NotificationRules, ParentSpace, RoomSummary, SpaceSummary};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::avatar::Avatar;
use home::{loose_sidebar, push_home};
pub use sidebar::{hide_muted, room_avatar};
use sidebar::{room_row, space_sidebar};

pub const DIRECT_MESSAGES: &str = "Direct messages";
const ROOMS: &str = "Rooms";

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum RailPlace {
    #[default]
    Direct,
    Rooms,
    Space(Arc<str>),
}

impl RailPlace {
    pub fn space(&self) -> Option<&Arc<str>> {
        match self {
            Self::Space(id) => Some(id),
            Self::Direct | Self::Rooms => None,
        }
    }
}

impl From<Option<Arc<str>>> for RailPlace {
    fn from(space: Option<Arc<str>>) -> Self {
        space.map_or(Self::Direct, Self::Space)
    }
}

pub struct RailItem {
    pub place: RailPlace,
    pub name: SharedString,
    pub avatar: Option<Avatar>,
    pub unread: bool,
    pub mentions: u32,
}

pub enum SidebarRow {
    Devices,
    Inbox,
    Invites(SharedString),
    Header(SharedString),
    Category {
        id: Arc<str>,
        name: SharedString,
        depth: u8,
    },
    Parent {
        name: SharedString,
        address: Arc<str>,
    },
    Room(RoomRow),
    CallMember {
        room_id: Arc<str>,
        user_id: Arc<str>,
        name: SharedString,
        avatar: Avatar,
        level: u8,
    },
}

impl SidebarRow {
    pub fn room_or_category(&self) -> Option<&Arc<str>> {
        match self {
            Self::Category { id, .. } => Some(id),
            Self::Room(room) => Some(&room.id),
            Self::CallMember { room_id, .. } => Some(room_id),
            _ => None,
        }
    }

    pub fn key(&self) -> (Discriminant<Self>, &str, &str) {
        let (id, person) = match self {
            Self::Category { id, .. } => (&**id, ""),
            Self::Room(room) => (&*room.id, ""),
            Self::CallMember {
                room_id, user_id, ..
            } => (&**room_id, &**user_id),
            Self::Header(title) => (title.as_ref(), ""),
            Self::Parent { address, .. } => (&**address, ""),
            Self::Devices | Self::Inbox | Self::Invites(_) => ("", ""),
        };
        (discriminant(self), id, person)
    }
}

pub struct RoomRow {
    pub id: Arc<str>,
    pub name: SharedString,
    pub direct: bool,
    pub joined: bool,
    pub invited: bool,
    pub unread: bool,
    pub mentions: u32,
    pub muted: bool,
    pub voice: bool,
    pub live: bool,
    pub note: SharedString,
    pub avatar: Option<Avatar>,
    pub direct_user: Option<Arc<str>>,
    pub level: u8,
}

pub struct InviteRow {
    pub room: RoomRow,
    pub kind: &'static str,
    pub inviter: Option<Arc<str>>,
}

pub type Offers = FxHashSet<Arc<str>>;
pub type SpaceNames = FxHashMap<Arc<str>, Option<Arc<str>>>;

pub struct Navigation {
    pub rail: Vec<RailItem>,
    pub sidebar: Vec<SidebarRow>,
    pub invites: Vec<InviteRow>,
    pub hint: bool,
    pub unnamed: Vec<ParentSpace>,
}

impl Navigation {
    pub fn mark_offers(&mut self, offers: &Offers, open: Option<&Arc<str>>) {
        let waits = |id: &Arc<str>| offers.contains(id) && Some(id) != open;
        for row in &mut self.sidebar {
            if let SidebarRow::Room(room) = row {
                room.unread |= waits(&room.id);
            }
        }
        if let Some(home) = self.rail.first_mut() {
            home.unread |= offers.iter().any(waits);
        }
    }

    pub fn build(
        rooms: &[RoomSummary],
        spaces: &[SpaceSummary],
        channels: &[Channel],
        place: &RailPlace,
        show_unjoined: bool,
        rules: &NotificationRules,
        names: &SpaceNames,
    ) -> Self {
        let by_id: FxHashMap<&str, &RoomSummary> =
            rooms.iter().map(|room| (&*room.id, room)).collect();
        let mut rail = Vec::with_capacity(spaces.len() + 2);
        let (direct, loose) = home_rooms(rooms, spaces);
        rail.push(rail_item(
            RailPlace::Direct,
            DIRECT_MESSAGES.into(),
            None,
            direct.iter().copied(),
            rules,
        ));
        if !loose.is_empty() {
            rail.push(rail_item(
                RailPlace::Rooms,
                ROOMS.into(),
                None,
                loose.iter().copied(),
                rules,
            ));
        }
        for space in spaces {
            let members = space
                .rooms
                .iter()
                .filter_map(|id| by_id.get(&**id).copied());
            rail.push(rail_item(
                RailPlace::Space(space.id.clone()),
                space.name.clone().into(),
                Some(Avatar::space(&space.name, space.avatar.clone())),
                members,
                rules,
            ));
        }
        let hint = place.space().is_some()
            && channels
                .iter()
                .any(|channel| channel.kind == ChannelKind::Room)
            && !channels.iter().any(|channel| {
                channel.kind == ChannelKind::Room && by_id.contains_key(&*channel.id)
            });
        let invites = invites(rooms, rules);
        let mut unnamed = Vec::new();
        let sidebar = match place {
            RailPlace::Direct => {
                let mut sidebar = Vec::with_capacity(direct.len() + 4);
                if !rooms.is_empty() {
                    sidebar.push(SidebarRow::Inbox);
                    sidebar.push(SidebarRow::Devices);
                }
                if !invites.is_empty() {
                    sidebar.push(SidebarRow::Invites(invites.len().to_string().into()));
                }
                push_home(&mut sidebar, &direct, DIRECT_MESSAGES, rules);
                sidebar
            }
            RailPlace::Rooms => {
                let joined = joined_spaces(rooms, spaces);
                loose_sidebar(&loose, &joined, names, &mut unnamed, rules)
            }
            RailPlace::Space(_) => space_sidebar(channels, &by_id, show_unjoined || hint, rules),
        };
        Self {
            rail,
            sidebar,
            invites,
            hint,
            unnamed,
        }
    }
}

fn invites(rooms: &[RoomSummary], rules: &NotificationRules) -> Vec<InviteRow> {
    let mut invites: Vec<InviteRow> = rooms
        .iter()
        .filter(|room| room.invited)
        .map(|room| InviteRow {
            room: room_row(room, rules.is_muted(&room.id)),
            inviter: room.invited_by.clone(),
            kind: if room.is_direct {
                "Direct message"
            } else if room.is_space {
                "Space"
            } else {
                "Room"
            },
        })
        .collect();
    invites.sort_by_key(|invite| !invite.room.direct);
    invites
}

fn joined_spaces<'a>(rooms: &'a [RoomSummary], spaces: &'a [SpaceSummary]) -> FxHashSet<&'a str> {
    spaces
        .iter()
        .map(|space| &*space.id)
        .chain(
            rooms
                .iter()
                .filter(|room| room.is_space && !room.invited)
                .map(|room| &*room.id),
        )
        .collect()
}
pub type Adopted = Vec<(usize, Arc<str>)>;

fn category_rooms(spaces: &[SpaceSummary], rooms: &[RoomSummary]) -> Adopted {
    let index: FxHashMap<&str, usize> = spaces
        .iter()
        .enumerate()
        .flat_map(|(position, space)| space.rooms.iter().map(move |id| (&**id, position)))
        .collect();
    rooms
        .iter()
        .filter(|room| !room.invited && !room.is_space && !index.contains_key(&*room.id))
        .filter_map(|room| {
            let parent = room.parent_space.as_ref()?;
            index
                .get(&*parent.id)
                .map(|position| (*position, room.id.clone()))
        })
        .collect()
}

impl super::ChatView {
    pub fn adopt_category_rooms(&mut self, force: bool) {
        let adopted = category_rooms(&self.raw_spaces, &self.rooms);
        if !force && adopted == self.adopted {
            return;
        }
        self.spaces = self.raw_spaces.clone();
        for (position, room_id) in &adopted {
            self.spaces[*position].rooms.push(room_id.clone());
        }
        self.adopted = adopted;
    }
}

fn is_replaced(room: &RoomSummary, rooms: &[RoomSummary]) -> bool {
    room.replaced_by.as_ref().is_some_and(|successor| {
        rooms
            .iter()
            .any(|other| other.id == *successor && !other.invited && !other.knocked)
    })
}

pub type Rooms<'a> = Vec<&'a RoomSummary>;

pub fn home_rooms<'a>(rooms: &'a [RoomSummary], spaces: &[SpaceSummary]) -> (Rooms<'a>, Rooms<'a>) {
    let in_spaces: FxHashSet<&str> = spaces
        .iter()
        .flat_map(|space| space.rooms.iter().map(|id| &**id))
        .collect();
    rooms
        .iter()
        .filter(|room| !is_replaced(room, rooms))
        .filter(|room| {
            room.invited || !room.is_space && (room.is_direct || !in_spaces.contains(&*room.id))
        })
        .partition(|room| room.invited || room.is_direct)
}

fn rail_item<'a>(
    place: RailPlace,
    name: SharedString,
    avatar: Option<Avatar>,
    rooms: impl Iterator<Item = &'a RoomSummary>,
    rules: &NotificationRules,
) -> RailItem {
    let audible = rooms.filter(|room| !rules.is_muted(&room.id));
    let (unread, mentions) = audible.fold((false, 0u32), |(unread, mentions), room| {
        (
            unread || room.marked_unread || room.unread_messages > 0,
            mentions.saturating_add(if room.is_direct {
                room.unread_messages.max(room.unread_mentions)
            } else {
                room.unread_mentions
            }),
        )
    });
    RailItem {
        place,
        name,
        avatar,
        unread,
        mentions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn room(id: &str, is_direct: bool, is_space: bool, unread: u32) -> RoomSummary {
        RoomSummary {
            id: id.into(),
            name: id.into(),
            is_direct,
            is_space,
            is_voice: false,
            encrypted: false,
            newcomers_read_history: false,
            unread_messages: unread,
            unread_mentions: 0,
            address: None,
            invited: false,
            invited_by: None,
            knocked: false,
            unread_is_estimate: false,
            marked_unread: false,
            place: kova_core::RoomPlace::Normal,
            replaced_by: None,
            replaces: None,
            server_notices: false,
            avatar: None,
            call_members: Vec::new(),
            direct_user: None,
            topic: Arc::default(),
            joined_members: 0,
            parent_space: None,
            rights: None,
        }
    }

    pub const INBOX: &str = "Inbox";
    pub const DEVICES: &str = "My devices";

    pub fn room_ids(sidebar: &[SidebarRow]) -> Vec<&str> {
        sidebar
            .iter()
            .map(|row| match row {
                SidebarRow::Header(title)
                | SidebarRow::Category { name: title, .. }
                | SidebarRow::Parent { name: title, .. } => title.as_ref(),
                SidebarRow::Inbox => INBOX,
                SidebarRow::Devices => DEVICES,
                SidebarRow::Invites(count) => count.as_ref(),
                SidebarRow::Room(room) => &*room.id,
                SidebarRow::CallMember { user_id, .. } => user_id,
            })
            .collect()
    }

    #[test]
    fn invites_leave_the_lists_for_one_entry_with_direct_messages_first() {
        let mut room_invite = room("room-invite", false, false, 0);
        room_invite.invited = true;
        let mut direct_invite = room("dm-invite", true, false, 0);
        direct_invite.invited = true;
        let rooms = [room_invite, room("joined", false, false, 0), direct_invite];
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Direct,
            true,
            &NotificationRules::default(),
            &SpaceNames::default(),
        );
        assert_eq!(room_ids(&navigation.sidebar), vec![INBOX, DEVICES, "2"]);
        let invites: Vec<(&str, &str)> = navigation
            .invites
            .iter()
            .map(|invite| (&*invite.room.id, invite.kind))
            .collect();
        assert_eq!(
            invites,
            vec![("dm-invite", "Direct message"), ("room-invite", "Room")]
        );
    }

    #[test]
    fn direct_messages_and_rooms_outside_spaces_have_their_own_lists() {
        let rooms = [
            room("dm", true, false, 0),
            room("space", false, true, 0),
            room("channel", false, false, 3),
            room("loose", false, false, 0),
        ];
        let spaces = [SpaceSummary {
            id: "space".into(),
            name: "My Server".into(),
            avatar: None,
            rooms: vec!["channel".into()],
        }];
        let build = |place: RailPlace| {
            Navigation::build(
                &rooms,
                &spaces,
                &[],
                &place,
                true,
                &NotificationRules::default(),
                &SpaceNames::default(),
            )
        };
        let navigation = build(RailPlace::Direct);
        assert_eq!(
            room_ids(&navigation.sidebar),
            vec![INBOX, DEVICES, DIRECT_MESSAGES, "dm"]
        );
        assert_eq!(room_ids(&build(RailPlace::Rooms).sidebar), vec!["loose"]);
        let rail: Vec<(&str, bool)> = navigation
            .rail
            .iter()
            .map(|item| (item.name.as_ref(), item.unread))
            .collect();
        assert_eq!(
            rail,
            vec![
                (DIRECT_MESSAGES, false),
                (ROOMS, false),
                ("My Server", true)
            ]
        );
    }

    #[test]
    fn without_loose_rooms_there_is_no_place_for_them() {
        let rooms = [room("dm", true, false, 0)];
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Direct,
            true,
            &NotificationRules::default(),
            &SpaceNames::default(),
        );
        assert_eq!(navigation.rail.len(), 1);
    }

    #[test]
    fn space_invites_show_in_home_but_joined_spaces_do_not() {
        let mut invite = room("invited-space", false, true, 0);
        invite.invited = true;
        let joined = room("joined-space", false, true, 0);
        let rooms = [invite, joined];
        let home: Vec<&str> = home_rooms(&rooms, &[])
            .0
            .iter()
            .map(|room| &*room.id)
            .collect();
        assert_eq!(home, vec!["invited-space"]);
    }

    #[test]
    fn muted_rooms_show_no_unread_state_in_the_sidebar_or_rail() {
        let mut mentioned = room("loud", false, false, 2);
        mentioned.unread_mentions = 1;
        let rooms = [room("quiet", false, false, 5), mentioned];
        let mut rules = NotificationRules::default();
        rules
            .rooms
            .insert("quiet".into(), kova_core::NotificationMode::Mute);
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Rooms,
            true,
            &rules,
            &SpaceNames::default(),
        );
        let rows: Vec<(bool, u32, bool)> = navigation
            .sidebar
            .iter()
            .filter_map(|row| match row {
                SidebarRow::Room(room) => Some((room.unread, room.mentions, room.muted)),
                _ => None,
            })
            .collect();
        assert_eq!(rows, vec![(false, 0, true), (true, 1, false)]);
        assert_eq!(navigation.rail[1].mentions, 1);
        rules
            .rooms
            .insert("loud".into(), kova_core::NotificationMode::Mute);
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Rooms,
            true,
            &rules,
            &SpaceNames::default(),
        );
        assert!(!navigation.rail[1].unread);
        assert_eq!(navigation.rail[1].mentions, 0);
    }

    #[test]
    fn the_rail_counts_direct_messages_and_mentions() {
        let mut mentioned = room("busy", false, false, 9);
        mentioned.unread_mentions = 2;
        let rooms = [room("dm", true, false, 3), mentioned];
        let rules = NotificationRules::default();
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Direct,
            true,
            &rules,
            &SpaceNames::default(),
        );
        let mentions: Vec<u32> = navigation.rail.iter().map(|item| item.mentions).collect();
        assert_eq!(mentions, vec![3, 2]);
    }

    #[test]
    fn rooms_in_categories_you_have_not_joined_belong_to_the_space() {
        let mut memes = room("memes", false, false, 0);
        memes.parent_space = Some(ParentSpace {
            id: "category".into(),
            via: Vec::new(),
        });
        let mut elsewhere = room("elsewhere", false, false, 0);
        elsewhere.parent_space = Some(ParentSpace {
            id: "outside".into(),
            via: Vec::new(),
        });
        let rooms = [memes, elsewhere, room("welcome", false, false, 0)];
        let spaces = [SpaceSummary {
            id: "space".into(),
            name: "Space".into(),
            avatar: None,
            rooms: vec!["welcome".into(), "category".into()],
        }];
        assert_eq!(
            category_rooms(&spaces, &rooms),
            vec![(0, Arc::<str>::from("memes"))]
        );
    }
}
