use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*};
use kith_core::{NotificationCommand, NotificationMode};

use crate::{notifications, ui::radio_row};

use super::{
    Settings,
    controls::{Page, button, group, note, page, row, switch},
    pages::toggle,
    view::SettingsView,
};

const GAP: f32 = 8.0;
const FIELD_WIDTH: f32 = 200.0;
const DEFAULT_CHOICES: [NotificationMode; 2] = [
    NotificationMode::AllMessages,
    NotificationMode::MentionsAndKeywords,
];

impl SettingsView {
    pub(super) fn add_keyword(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keyword = self.keyword.read(cx).text().trim().to_string();
        if !keyword.is_empty() {
            self.client
                .notifications(NotificationCommand::AddKeyword(keyword));
            self.keyword.update(cx, |input, cx| input.clear(window, cx));
        }
    }

    pub(super) fn render_notifications(&self, settings: &Settings, cx: &mut Context<Self>) -> Page {
        let rules = notifications::rules(cx);
        let room_mentions = rules.room_mentions;
        let mut keywords = vec![row(
            "Add a keyword",
            "Messages that contain it notify you like a mention.",
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(div().w(px(FIELD_WIDTH)).child(self.keyword.clone()))
                .child(button(
                    "add-keyword",
                    "Add",
                    true,
                    Box::new(|this, _, window, cx| this.add_keyword(window, cx)),
                    cx,
                ))
                .into_any_element(),
        )];
        keywords.extend(rules.keywords.iter().enumerate().map(|(index, keyword)| {
            let removed = keyword.clone();
            row(
                SharedString::from(keyword.clone()),
                "",
                button(
                    ("remove-keyword", index),
                    "Remove",
                    false,
                    Box::new(move |this, _, _, _| {
                        this.client
                            .notifications(NotificationCommand::RemoveKeyword(removed.clone()))
                    }),
                    cx,
                ),
            )
        }));
        page(
            "Notifications",
            "What notifies you, synced with your other apps through your homeserver. Rooms and spaces can change this from their menu.",
            vec![
                group(
                    "Desktop notifications",
                    vec![
                        toggle(
                            "notifications",
                            "Show desktop notifications",
                            "While the window is not focused or another room is open. Only on this computer.",
                            settings.notifications,
                            |s| &mut s.notifications,
                            cx,
                        ),
                        toggle(
                            "notification-sounds",
                            "Play a sound",
                            "With each notification, for messages and invites. Several at once make one sound.",
                            settings.notification_sounds,
                            |s| &mut s.notification_sounds,
                            cx,
                        ),
                    ],
                ),
                group(
                    "Notify me about",
                    vec![
                        row(
                            "Direct messages",
                            "Every new message, or only mentions and keywords.",
                            choices("direct-default", true, rules.direct_default, cx),
                        ),
                        row(
                            "Rooms",
                            "Rooms with more than two people.",
                            choices("group-default", false, rules.group_default, cx),
                        ),
                        row(
                            "@room",
                            "When someone mentions everyone in a room.",
                            switch(
                                "room-mentions",
                                room_mentions,
                                move |this, _| {
                                    this.client
                                        .notifications(NotificationCommand::SetRoomMentions(
                                            !room_mentions,
                                        ))
                                },
                                cx,
                            ),
                        ),
                    ],
                ),
                group("Keywords", {
                    if rules.keywords.is_empty() {
                        keywords.push(note("No keywords yet."));
                    }
                    keywords
                }),
                self.render_emails(cx),
            ],
        )
    }
}

fn choices(
    id: &'static str,
    direct: bool,
    current: NotificationMode,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    div()
        .flex()
        .gap(px(GAP))
        .children(DEFAULT_CHOICES.into_iter().map(|mode| {
            radio_row(
                (id, mode as usize),
                notifications::label(mode),
                mode == current,
            )
            .on_click(cx.listener(move |this, _, _, _| {
                this.client
                    .notifications(NotificationCommand::SetDefault { direct, mode })
            }))
        }))
        .into_any_element()
}
