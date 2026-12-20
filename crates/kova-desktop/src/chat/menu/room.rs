use gpui::{Context, Pixels, Point, Window};
use kova_core::{MembershipChange, ReportTarget, RoomPlace, RoomSummary};

use crate::icons;

use super::{Confirm, ConfirmAction, Entry, Item, MenuAction, notification_entry};
use crate::chat::{ChatView, navigation::SidebarRow, server::ServerAction};

fn place_entries(room: &RoomSummary) -> [Entry; 2] {
    let entry = |icon, label, place| {
        let current = room.place == place;
        Entry::Item(
            Item::new(
                icon,
                label,
                MenuAction::SetPlace {
                    room_id: room.id.clone(),
                    place: if current { RoomPlace::Normal } else { place },
                },
            )
            .checked(current),
        )
    };
    [
        entry(icons::STAR_OUTLINE, "Favorite", RoomPlace::Favourite),
        entry(icons::ARROW_DOWN, "Low priority", RoomPlace::LowPriority),
    ]
}

impl ChatView {
    pub fn open_room_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(SidebarRow::Room(row)) = self.navigation.sidebar.get(index) else {
            return;
        };
        let summary = self.rooms.iter().find(|room| room.id == row.id);
        let connected = summary.is_some_and(|room| {
            room.call_members
                .iter()
                .any(|member| *member.user_id == *self.user_id)
        });
        let mut entries = vec![
            Entry::Item(
                Item::new(
                    icons::CHECK_ALL,
                    "Mark as read",
                    MenuAction::MarkRead(vec![row.id.clone()]),
                )
                .enabled(row.unread || row.mentions > 0),
            ),
            Entry::Item(
                Item::new(
                    icons::MESSAGE,
                    "Mark as unread",
                    MenuAction::MarkUnread(row.id.clone()),
                )
                .enabled(row.joined && !row.unread && row.mentions == 0),
            ),
            Entry::Item(Item::new(
                icons::LINK,
                "Copy link",
                MenuAction::Link {
                    room_id: row.id.clone(),
                    event_id: None,
                },
            )),
        ];
        if let Some(summary) = summary.filter(|_| row.joined) {
            entries.extend(place_entries(summary));
        }
        if row.joined {
            entries.push(notification_entry(vec![row.id.clone()], position, cx));
            entries.push(Entry::Item(Item::new(
                icons::IMAGE,
                "Pictures and videos",
                MenuAction::PreviewsMenu {
                    room_id: row.id.clone(),
                    position,
                },
            )));
        }
        if row.joined && crate::server_features::get(cx).jump_to_date {
            entries.push(Entry::Item(Item::new(
                icons::CALENDAR,
                "Jump to a date",
                MenuAction::JumpToDate(row.id.clone()),
            )));
        }
        let may_call = connected || self.rights_in(&row.id).allow(|rights| rights.call);
        if row.joined && !row.direct && may_call {
            entries.push(Entry::Item(if connected {
                Item::new(icons::HANG_UP, "Disconnect", MenuAction::LeaveVoice).danger()
            } else {
                Item::new(
                    icons::PHONE,
                    "Join voice",
                    MenuAction::JoinVoice {
                        position,
                        room_id: row.id.clone(),
                        name: row.name.clone(),
                    },
                )
            }));
        }
        let space_id = self.place.space().cloned();
        let server =
            |icon, label, action| Entry::Item(Item::new(icon, label, MenuAction::Server(action)));
        let room_id = row.id.clone();
        let has_settings = row.joined && (space_id.is_some() || !row.direct);
        entries.push(Entry::Separator);
        if has_settings && self.rights_in(&room_id).allow(|rights| rights.invite) {
            entries.push(server(
                icons::ACCOUNT_PLUS,
                "Invite people",
                ServerAction::Invite {
                    room_id: room_id.clone(),
                },
            ));
        }
        if has_settings {
            entries.push(server(
                icons::SETTINGS,
                "Room settings",
                ServerAction::ChannelSettings {
                    room_id: room_id.clone(),
                },
            ));
        }
        if let Some(space_id) = space_id.filter(|_| self.may_arrange(&room_id)) {
            entries.extend([Entry::Item(Item::new(
                icons::FOLDER_MOVE,
                "Move to category",
                MenuAction::MoveMenu {
                    space_id: space_id.clone(),
                    room_id: room_id.clone(),
                    position,
                },
            ))]);
        }
        if row.joined {
            let (label, title, button) = if row.direct {
                (
                    "Close conversation",
                    format!("Close the conversation with {}?", row.name),
                    "Close",
                )
            } else {
                ("Leave room", format!("Leave {}?", row.name), "Leave")
            };
            entries.push(Entry::Separator);
            entries.push(Entry::Item(
                Item::new(
                    icons::FLAG,
                    "Report room",
                    MenuAction::Report {
                        target: ReportTarget::Room(row.id.clone()),
                        name: row.name.clone(),
                    },
                )
                .danger(),
            ));
            if !summary.is_some_and(|room| room.server_notices) {
                entries.push(Entry::Item(
                    Item::new(
                        icons::DOOR_OPEN,
                        label,
                        MenuAction::Confirm(Confirm {
                            title: title.into(),
                            hint: "You can join again later if the room is open to you.",
                            button,
                            action: ConfirmAction::Membership(MembershipChange::Leave(
                                row.id.clone(),
                            )),
                        }),
                    )
                    .danger(),
                ));
            }
        }
        self.open_menu(position, entries, window, cx);
    }
}
