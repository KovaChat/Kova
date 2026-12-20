use std::sync::Arc;

use gpui::{Context, Pixels, Point, Window};
use kova_core::{ChannelKind, RoomSummary};

use crate::icons;

use super::{Entry, Item, MenuAction, notification_entry};
use crate::chat::{
    ChatView,
    navigation::{RailPlace, home_rooms},
    server::ServerAction,
};

fn unread(rooms: &[&RoomSummary]) -> Vec<Arc<str>> {
    rooms
        .iter()
        .filter(|room| room.unread_messages > 0 || room.unread_mentions > 0 || room.marked_unread)
        .map(|room| room.id.clone())
        .collect()
}

impl ChatView {
    pub fn open_space_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.navigation.rail.get(index) else {
            return;
        };
        let Some(space_id) = item.place.space().cloned() else {
            let (direct, loose) = home_rooms(&self.rooms, &self.spaces);
            let rooms = unread(if item.place == RailPlace::Rooms {
                &loose
            } else {
                &direct
            });
            let entries = vec![
                Entry::Item(
                    Item::new(
                        icons::CHECK_ALL,
                        "Mark all as read",
                        MenuAction::MarkRead(rooms),
                    )
                    .enabled(item.unread || item.mentions > 0),
                ),
                Entry::Item(Item::new(
                    icons::ADD,
                    "Create a space",
                    MenuAction::Server(ServerAction::CreateServer),
                )),
                Entry::Item(Item::new(
                    icons::CHANNEL,
                    "Create a room",
                    MenuAction::Server(ServerAction::CreateRoom),
                )),
            ];
            self.open_menu(position, entries, window, cx);
            return;
        };
        let space_rooms: Vec<&RoomSummary> = self
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .map(|space| {
                let selected = self.place.space() == Some(&space_id);
                self.rooms
                    .iter()
                    .filter(|room| {
                        space.rooms.contains(&room.id)
                            || selected && self.channels.iter().any(|channel| channel.id == room.id)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let server =
            |icon, label, action| Entry::Item(Item::new(icon, label, MenuAction::Server(action)));
        let mut entries = vec![
            Entry::Item(
                Item::new(
                    icons::CHECK_ALL,
                    "Mark all as read",
                    MenuAction::MarkRead(unread(&space_rooms)),
                )
                .enabled(item.unread || item.mentions > 0),
            ),
            Entry::Item(Item::new(
                icons::LINK,
                "Copy link",
                MenuAction::Link {
                    room_id: space_id.clone(),
                    event_id: None,
                },
            )),
            notification_entry(
                space_rooms.iter().map(|room| room.id.clone()).collect(),
                position,
                cx,
            ),
            Entry::Separator,
        ];
        if self.rights_in(&space_id).allow(|rights| rights.invite) {
            entries.push(server(
                icons::ACCOUNT_PLUS,
                "Invite people",
                ServerAction::Invite {
                    room_id: space_id.clone(),
                },
            ));
        }
        entries.extend([
            server(
                icons::SETTINGS,
                "Space settings",
                ServerAction::ServerSettings {
                    space_id: space_id.clone(),
                },
            ),
            Entry::Item(Item::new(
                icons::ACCOUNT_EDIT,
                "Space profile",
                MenuAction::ServerProfile {
                    space_id: space_id.clone(),
                    name: item.name.clone(),
                    position,
                },
            )),
        ]);
        if self.may_manage(&space_id) {
            entries.extend([
                server(
                    icons::CHANNEL,
                    "Create room",
                    ServerAction::CreateChannel {
                        space_id: space_id.clone(),
                        kind: ChannelKind::Room,
                        parent: None,
                    },
                ),
                server(
                    icons::FOLDER_PLUS,
                    "Create category",
                    ServerAction::CreateChannel {
                        space_id: space_id.clone(),
                        kind: ChannelKind::Category,
                        parent: None,
                    },
                ),
            ]);
        }
        entries.extend([
            Entry::Separator,
            Entry::Item(
                Item::new(
                    icons::DOOR_OPEN,
                    "Leave space",
                    MenuAction::Server(ServerAction::LeaveServer { space_id }),
                )
                .danger(),
            ),
        ]);
        self.open_menu(position, entries, window, cx);
    }
}
