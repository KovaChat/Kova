use std::sync::Arc;

use kova_core::{NotificationRules, ParentSpace, RoomPlace, RoomSummary};
use rustc_hash::FxHashSet;

use super::sidebar::push_room;
use super::{ROOMS, SidebarRow, SpaceNames};

const FAVOURITES: &str = "Favorites";
const LOW_PRIORITY: &str = "Low priority";

pub fn push_home(
    sidebar: &mut Vec<SidebarRow>,
    rooms: &[&RoomSummary],
    title: &'static str,
    rules: &NotificationRules,
) {
    push_placed(sidebar, rooms, RoomPlace::Favourite, rules);
    push_section(sidebar, rooms, RoomPlace::Normal, title, rules);
    push_placed(sidebar, rooms, RoomPlace::LowPriority, rules);
}

pub fn loose_sidebar(
    rooms: &[&RoomSummary],
    joined: &FxHashSet<&str>,
    names: &SpaceNames,
    unnamed: &mut Vec<ParentSpace>,
    rules: &NotificationRules,
) -> Vec<SidebarRow> {
    let mut sidebar = Vec::with_capacity(rooms.len() + 3);
    let mut parents: Vec<(&ParentSpace, &Arc<str>, Vec<&RoomSummary>)> = Vec::new();
    let mut loose = Vec::with_capacity(rooms.len());
    push_placed(&mut sidebar, rooms, RoomPlace::Favourite, rules);
    for room in rooms
        .iter()
        .filter(|room| !room.invited && room.place == RoomPlace::Normal)
    {
        let Some(parent) = outside_parent(room, joined) else {
            loose.push(*room);
            continue;
        };
        let Some(name) = names.get(&parent.id) else {
            if !unnamed.iter().any(|known| known.id == parent.id) {
                unnamed.push(parent.clone());
            }
            loose.push(*room);
            continue;
        };
        let Some(name) = name else {
            loose.push(*room);
            continue;
        };
        match parents.iter_mut().find(|(known, ..)| known.id == parent.id) {
            Some((.., members)) => members.push(room),
            None => parents.push((parent, name, vec![room])),
        }
    }
    let first = sidebar.is_empty();
    push_section(&mut sidebar, &loose, RoomPlace::Normal, ROOMS, rules);
    if first && !loose.is_empty() {
        sidebar.remove(0);
    }
    parents.sort_by_cached_key(|(_, name, _)| name.to_lowercase());
    for (parent, name, members) in parents {
        sidebar.push(SidebarRow::Parent {
            name: name.clone().into(),
            address: super::super::explore::space_address(&parent.id, &parent.via),
        });
        for room in members {
            push_room(&mut sidebar, room, 0, rules);
        }
    }
    push_placed(&mut sidebar, rooms, RoomPlace::LowPriority, rules);
    sidebar
}

pub(super) fn push_placed(
    sidebar: &mut Vec<SidebarRow>,
    rooms: &[&RoomSummary],
    place: RoomPlace,
    rules: &NotificationRules,
) {
    let title = match place {
        RoomPlace::Favourite => FAVOURITES,
        RoomPlace::LowPriority => LOW_PRIORITY,
        RoomPlace::Normal => return,
    };
    push_section(sidebar, rooms, place, title, rules);
}

fn push_section(
    sidebar: &mut Vec<SidebarRow>,
    rooms: &[&RoomSummary],
    place: RoomPlace,
    title: &'static str,
    rules: &NotificationRules,
) {
    let mut section = rooms
        .iter()
        .filter(|room| !room.invited && room.place == place)
        .peekable();
    if section.peek().is_some() {
        sidebar.push(SidebarRow::Header(title.into()));
    }
    for room in section {
        push_room(sidebar, room, 0, rules);
    }
}

fn outside_parent<'a>(room: &'a RoomSummary, joined: &FxHashSet<&str>) -> Option<&'a ParentSpace> {
    room.parent_space
        .as_ref()
        .filter(|parent| !room.invited && !room.is_direct && !joined.contains(&*parent.id))
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            Navigation, RailPlace,
            tests::{room, room_ids},
        },
        *,
    };

    #[test]
    fn rooms_of_spaces_you_are_not_in_group_under_the_space_name() {
        let parent = |id: &str| {
            Some(ParentSpace {
                id: id.into(),
                via: vec!["example.org".into()],
            })
        };
        let mut first = room("first", false, false, 0);
        first.parent_space = parent("!outside");
        let mut second = room("second", false, false, 0);
        second.parent_space = parent("!outside");
        let mut inside = room("inside", false, false, 0);
        inside.parent_space = parent("!joined");
        let rooms = [
            first,
            room("loose", false, false, 0),
            second,
            inside,
            room("!joined", false, true, 0),
        ];
        let mut names = SpaceNames::default();
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Rooms,
            true,
            &NotificationRules::default(),
            &names,
        );
        assert_eq!(
            room_ids(&navigation.sidebar),
            vec!["first", "loose", "second", "inside"]
        );
        assert_eq!(navigation.unnamed, vec![parent("!outside").unwrap()]);
        names.insert("!outside".into(), Some("Outside".into()));
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Rooms,
            true,
            &NotificationRules::default(),
            &names,
        );
        assert_eq!(
            room_ids(&navigation.sidebar),
            vec!["loose", "inside", "Outside", "first", "second"]
        );
        assert!(matches!(
            &navigation.sidebar[2],
            SidebarRow::Parent { name, address }
                if name.as_ref() == "Outside"
                    && &**address == "https://matrix.to/#/!outside?via=example.org"
        ));
        assert!(navigation.unnamed.is_empty());
        names.insert("!outside".into(), None);
        let navigation = Navigation::build(
            &rooms,
            &[],
            &[],
            &RailPlace::Rooms,
            true,
            &NotificationRules::default(),
            &names,
        );
        assert_eq!(navigation.sidebar.len(), 4);
        assert!(navigation.unnamed.is_empty());
    }
}
