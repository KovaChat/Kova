use crate::zoom::px;
use gpui::{AnyElement, ClickEvent, Context, SharedString, Window, div, prelude::*, rgb};
use kova_core::{ChannelKind, RoomSummary};

use crate::{
    avatar::Avatar,
    icons::{self, Icon},
    logo, people, skeleton, theme,
    ui::empty::{big_icon, text, title},
};

use super::{
    ChatView,
    invites::Page,
    members::Crowd,
    server::ServerAction,
    timeline::{Receipts, Row},
};

const WIDTH: f32 = 420.0;
const PADDING: f32 = 16.0;
const GAP: f32 = 8.0;
const ICON_SIZE: f32 = 48.0;
const ACTION_HEIGHT: f32 = 40.0;
const ACTION_ICON_SIZE: f32 = 18.0;

type Handler = fn(&mut ChatView, &mut Window, &mut Context<ChatView>);

impl ChatView {
    pub fn render_main(&self, timeline: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        match self.shown_page() {
            Some(Page::Invites) => return self.render_invites(cx),
            Some(Page::Inbox) => return self.render_inbox(cx),
            Some(Page::Devices) => return self.render_devices(cx),
            None => {}
        }
        let Some(room) = &self.open_room else {
            return self.render_no_room(cx);
        };
        if self.rows.iter().any(|row| matches!(row, Row::Message(_))) {
            return timeline;
        }
        if self.reached_start {
            let start = self.render_room_start(room, cx);
            let transfers = self.room_transfers(cx);
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .when(!transfers.is_empty(), |this| this.pb(px(GAP)))
                .child(start)
                .children(transfers)
                .into_any_element();
        }
        if self.rows.is_empty() || self.loading_history {
            return skeleton::messages();
        }
        timeline
    }

    pub fn close_room(&mut self) {
        self.park_attachments();
        if self.open_room.take().is_some() {
            self.client.close_room();
            self.rows_follow.restart();
            self.rows.clear();
            self.receipts = Receipts::default();
            self.list_state.reset(0);
            self.roster.clear();
            self.crowd = Crowd::default();
        }
    }

    fn render_no_room(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.is_loading_rooms() {
            return div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .child(skeleton::spinner(cx))
                .into_any_element();
        }
        let in_space = self.place.space().is_some();
        let may_create = self
            .place
            .space()
            .is_none_or(|space| self.may_manage(space));
        let hint = if self.navigation.sidebar.is_empty() {
            if in_space && !may_create {
                "This space has no rooms yet."
            } else if in_space {
                "This space has no rooms yet. Create one to get started."
            } else {
                "You are not in any rooms yet. Join one, message someone, or create a room or space."
            }
        } else {
            "Pick a room on the left, or start something new."
        };
        let create: (Icon, &'static str, Handler) = if in_space {
            (icons::CHANNEL, "Create a room", |this, window, cx| {
                if let Some(space_id) = this.place.space().cloned() {
                    this.server_action(
                        ServerAction::CreateChannel {
                            space_id,
                            kind: ChannelKind::Room,
                            parent: None,
                        },
                        window,
                        cx,
                    );
                }
            })
        } else {
            (icons::ADD, "Create a space", |this, window, cx| {
                this.server_action(ServerAction::CreateServer, window, cx)
            })
        };
        let icon = match self.place.space() {
            Some(_) => self
                .navigation
                .rail
                .iter()
                .find(|item| item.place == self.place)
                .and_then(|item| item.avatar.as_ref())
                .map(|avatar| self.avatars.render(avatar, ICON_SIZE)),
            None => None,
        }
        .unwrap_or_else(|| {
            if in_space {
                big_icon(icons::CHANNEL)
            } else {
                big_icon(logo::mark(ICON_SIZE))
            }
        });
        centered(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(icon)
                .child(title(if in_space {
                    self.space_title()
                } else {
                    "Welcome to Kova".into()
                }))
                .child(text(hint))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(theme::CARD_GAP))
                        .mt(px(PADDING))
                        .child(action(
                            "find",
                            icons::SEARCH,
                            "Find a room or person",
                            "Ctrl+K",
                            |this, window, cx| this.toggle_switcher(window, cx),
                            cx,
                        ))
                        .child(action(
                            "join",
                            icons::MESSAGE,
                            "Join a room or message someone",
                            crate::shortcuts::OPEN_JOIN.label,
                            |this, window, cx| this.open_join(window, cx),
                            cx,
                        ))
                        .when(may_create, |this| {
                            this.child(action("create", create.0, create.1, "", create.2, cx))
                        })
                        .when(!in_space, |this| {
                            this.child(action(
                                "create-room",
                                icons::CHANNEL,
                                "Create a room",
                                "",
                                |this, window, cx| {
                                    this.server_action(ServerAction::CreateRoom, window, cx)
                                },
                                cx,
                            ))
                        }),
                )
                .into_any_element(),
        )
    }

    fn render_room_start(&self, room: &RoomSummary, cx: &mut Context<Self>) -> AnyElement {
        let name = people::room_name(room.direct_user.as_deref(), &room.name, cx);
        let alone = room.joined_members <= 1;
        let heading: SharedString = if room.is_direct {
            format!("This is the start of your conversation with {name}").into()
        } else {
            format!("Welcome to {name}").into()
        };
        let hint = if room.replaced_by.is_some() {
            "Nothing was written here before the room was replaced."
        } else if alone && !self.may_here(|rights| rights.invite) {
            "You are the only one here."
        } else if !self.may_write() {
            "This is the beginning of the room. Nothing was written here yet."
        } else if alone {
            "You are the only one here, so nobody else sees new messages. Invite someone or leave the room."
        } else {
            "This is the beginning of the room. Send the first message below."
        };
        let icon = match &room.avatar {
            Some(media) => self
                .avatars
                .render(&Avatar::new(&room.id, Some(media.clone())), ICON_SIZE),
            None => big_icon(if room.is_direct {
                icons::MENTION
            } else {
                icons::CHANNEL
            }),
        };
        let can_invite = alone && !room.is_direct && self.may_here(|rights| rights.invite);
        centered(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(icon)
                .child(title(heading))
                .when(!room.topic.is_empty(), |this| {
                    this.child(
                        div()
                            .w_full()
                            .whitespace_normal()
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(SharedString::from(room.topic.clone())),
                    )
                })
                .child(text(hint))
                .when(can_invite, |this| {
                    this.child(div().mt(px(GAP)).child(action(
                        "invite-here",
                        icons::ACCOUNT_PLUS,
                        "Invite people",
                        "",
                        |this, window, cx| {
                            if let Some(room_id) =
                                this.open_room.as_ref().map(|room| room.id.clone())
                            {
                                this.server_action(ServerAction::Invite { room_id }, window, cx);
                            }
                        },
                        cx,
                    )))
                })
                .into_any_element(),
        )
    }

    pub(super) fn render_no_transfers(&self, cx: &mut Context<Self>) -> AnyElement {
        centered(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(big_icon(icons::SEND))
                .child(title("Send files to your other devices"))
                .child(text(
                    "Files you send here go straight to your other device.",
                ))
                .child(div().mt(px(PADDING)).child(action(
                    "send-to-devices",
                    icons::FILE,
                    "Send a file",
                    "",
                    |this, _, cx| {
                        let own_id = people::own_id(cx).unwrap_or_default();
                        this.pick_to_send(own_id, cx);
                    },
                    cx,
                )))
                .into_any_element(),
        )
    }
}

fn centered(content: AnyElement) -> AnyElement {
    div()
        .id("main-empty")
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .p(px(PADDING))
        .overflow_y_scroll()
        .child(div().w(px(WIDTH)).max_w_full().child(content))
        .into_any_element()
}

fn action(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    keys: &'static str,
    handler: Handler,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(GAP))
        .h(px(ACTION_HEIGHT))
        .px(px(PADDING - GAP / 2.0))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .text_color(rgb(theme::TEXT))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::SELECTED)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| handler(this, window, cx)))
        .child(
            div()
                .flex_none()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(icon.size(ACTION_ICON_SIZE)),
        )
        .child(div().flex_1().min_w_0().truncate().child(label))
        .when(!keys.is_empty(), |this| {
            this.child(
                div()
                    .flex_none()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child(keys),
            )
        })
        .into_any_element()
}
