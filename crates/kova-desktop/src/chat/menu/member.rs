use std::sync::Arc;

use gpui::{Context, Pixels, Point, SharedString, Window};
use kova_core::{Moderation, ReportTarget};

use crate::{icons, people};

use super::{Entry, Item, MenuAction};
use crate::chat::ChatView;

impl ChatView {
    pub fn open_member_menu(
        &mut self,
        user_id: Arc<str>,
        fallback_name: Option<SharedString>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(room) = &self.open_room else {
            return;
        };
        let Some(name) = self.member_name(&user_id).or(fallback_name) else {
            return;
        };
        let shown_name = people::name(&user_id, name.clone(), cx);
        let (can_kick, can_ban) = self.moderation_of(&user_id);
        let own = *user_id == *self.user_id;
        let moderation = |icon, label: &'static str, moderation, allowed: bool| {
            allowed.then(|| {
                Entry::Item(
                    Item::new(
                        icon,
                        label,
                        MenuAction::Moderate {
                            room_id: room.id.clone(),
                            user_id: user_id.clone(),
                            name: shown_name.clone(),
                            moderation,
                        },
                    )
                    .danger(),
                )
            })
        };
        let mut entries = vec![Entry::Item(Item::new(
            icons::ACCOUNT,
            "Profile",
            MenuAction::Profile {
                user_id: user_id.clone(),
                position,
            },
        ))];
        if self.may_write() {
            entries.push(Entry::Item(Item::new(
                icons::MENTION,
                "Mention",
                MenuAction::Mention {
                    user_id: user_id.clone(),
                    name: name.clone(),
                },
            )));
        }
        if !own {
            entries.push(Entry::Item(Item::new(
                icons::MESSAGE,
                "Message",
                MenuAction::Message(user_id.clone()),
            )));
        }
        entries.push(Entry::Item(Item::new(
            icons::COPY,
            "Copy user ID",
            MenuAction::Copy(user_id.clone().into()),
        )));
        if !own {
            let nicknamed = people::nickname(&user_id, cx).is_some();
            entries.push(Entry::Item(Item::new(
                icons::ACCOUNT_EDIT,
                if nicknamed {
                    "Change nickname"
                } else {
                    "Set nickname"
                },
                MenuAction::Nickname {
                    user_id: user_id.clone(),
                    name: name.clone(),
                    position,
                },
            )));
            if nicknamed {
                entries.push(Entry::Item(Item::new(
                    icons::CLOSE,
                    "Remove nickname",
                    MenuAction::RemoveNickname(user_id.clone()),
                )));
            }
            let ignored = people::is_ignored(&user_id, cx);
            entries.push(Entry::Item(Item::new(
                if ignored { icons::EYE } else { icons::EYE_OFF },
                if ignored { "Stop ignoring" } else { "Ignore" },
                MenuAction::SetIgnored {
                    user_id: user_id.clone(),
                    ignored: !ignored,
                },
            )));
        }
        if !own {
            entries.push(Entry::Item(Item::new(
                icons::SHIELD_LOCK,
                "Verify",
                MenuAction::Verify(user_id.clone()),
            )));
        }
        entries.push(Entry::Separator);
        entries.extend(
            [
                moderation(
                    icons::ACCOUNT_REMOVE,
                    "Remove from the room",
                    Moderation::Kick,
                    can_kick,
                ),
                moderation(icons::BAN, "Ban", Moderation::Ban, can_ban),
            ]
            .into_iter()
            .flatten(),
        );
        if !own {
            entries.push(Entry::Item(
                Item::new(
                    icons::FLAG,
                    "Report",
                    MenuAction::Report {
                        target: ReportTarget::User(user_id.clone()),
                        name: shown_name.clone(),
                    },
                )
                .danger(),
            ));
        }
        entries.extend(self.sound_entries(&user_id, cx));
        self.open_menu(position, entries, window, cx);
    }
}
