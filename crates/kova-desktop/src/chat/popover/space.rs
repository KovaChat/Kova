use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*};
use jiff::{Timestamp, ToSpan, tz::TimeZone};
use kova_core::{ChannelKind, MembershipChange, NotificationCommand, NotificationMode};

use crate::{
    notifications,
    settings::Settings,
    theme,
    ui::{divider, menu_row, menu_rows, popover, radio_row},
};

use super::{
    super::{ChatView, server::ServerAction, timeline::format_time},
    Popover, closes_flyout, flyout_row, note_text, plain_row, swallow_clicks,
};

const LEFT: f32 = 64.0;
const TOP: f32 = 54.0;
const WIDTH: f32 = 220.0;
const FLYOUT_LEFT: f32 = 290.0;
const FLYOUT_TOP: f32 = 118.0;
const FLYOUT_WIDTH: f32 = 224.0;
const MUTE_HOURS: i64 = 1;
const UNTIL_FORMAT_24: &str = "until %H:%M";
const UNTIL_FORMAT_12: &str = "until %-I:%M %p";
const CHOICES: [(&str, &str, NotificationMode); 3] = [
    ("notify-all", "All messages", NotificationMode::AllMessages),
    (
        "notify-mentions",
        "Mentions and keywords",
        NotificationMode::MentionsAndKeywords,
    ),
    ("notify-none", "Mute", NotificationMode::Mute),
];

#[derive(Default)]
pub struct SpacePopover {
    pub flyout: bool,
}

impl ChatView {
    pub fn toggle_space_popover(&mut self, cx: &mut Context<Self>) {
        if self.close_popover(cx) || self.place.space().is_none() {
            return;
        }
        self.popover = Some(Popover::Space(SpacePopover::default()));
        cx.notify();
    }

    pub fn space_popover_open(&self) -> bool {
        matches!(self.popover, Some(Popover::Space(_)))
    }

    pub fn mark_space_read(&mut self) {
        if let Some(space) = self.place.space().cloned() {
            self.client
                .change_membership(MembershipChange::MarkSpaceRead(space));
        }
    }

    fn server_row(
        &self,
        id: &'static str,
        label: &'static str,
        action: ServerAction,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = plain_row(id, label, SharedString::default(), false).on_click(cx.listener(
            move |this, _, window, cx| {
                this.close_popover(cx);
                this.server_action(action.clone(), window, cx)
            },
        ));
        closes_flyout(row, cx).into_any_element()
    }

    pub(super) fn render_space_popover(
        &self,
        space: &SpacePopover,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(space_id) = self.place.space().cloned() else {
            return Vec::new();
        };
        let hidden = cx.global::<Settings>().hide_muted_rooms;
        let mark_read = plain_row("space-read", "Mark all as read", "Shift Esc".into(), false)
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_popover(cx);
                this.mark_space_read()
            }));
        let hide_muted = plain_row(
            "space-hide-muted",
            if hidden {
                "Show muted rooms"
            } else {
                "Hide muted rooms"
            },
            SharedString::default(),
            false,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.close_popover(cx);
            this.change_settings(|settings| settings.hide_muted_rooms = !hidden, cx);
        }));
        let leave = menu_row("space-leave", false, theme::ERROR)
            .child("Leave space")
            .on_click(cx.listener({
                let space_id = space_id.clone();
                move |this, _, window, cx| {
                    this.close_popover(cx);
                    let space_id = space_id.clone();
                    this.server_action(ServerAction::LeaveServer { space_id }, window, cx)
                }
            }));
        let invite = self
            .rights_in(&space_id)
            .allow(|rights| rights.invite)
            .then(|| {
                let room_id = space_id.clone();
                let action = ServerAction::Invite { room_id };
                self.server_row("space-invite", "Invite people", action, cx)
            });
        let create = self.may_manage(&space_id).then(|| {
            let action = ServerAction::CreateChannel {
                space_id: space_id.clone(),
                kind: ChannelKind::Room,
                parent: None,
            };
            self.server_row("space-create-room", "Create room", action, cx)
        });
        let panel = swallow_clicks(popover("space-popover"))
            .absolute()
            .left(px(LEFT))
            .top(px(TOP))
            .w(px(WIDTH))
            .child(
                menu_rows()
                    .children(invite)
                    .child(closes_flyout(mark_read, cx))
                    .child(flyout_row(
                        "space-notifications",
                        "Notifications",
                        SharedString::default(),
                        space.flyout,
                        cx,
                    ))
                    .child(self.server_row(
                        "space-settings",
                        "Space settings",
                        ServerAction::ServerSettings {
                            space_id: space_id.clone(),
                        },
                        cx,
                    ))
                    .child(divider())
                    .children(create)
                    .child(closes_flyout(hide_muted, cx))
                    .child(divider())
                    .child(closes_flyout(leave, cx)),
            );
        let mut panels = vec![panel.into_any_element()];
        if space.flyout {
            panels.push(render_notifications(space_id, cx));
        }
        panels
    }
}

fn render_notifications(space_id: Arc<str>, cx: &mut Context<ChatView>) -> AnyElement {
    let rules = notifications::rules(cx);
    let mode = rules
        .spaces
        .get(&space_id)
        .copied()
        .unwrap_or(rules.group_default);
    let choices = CHOICES.map(|(id, label, choice)| {
        let space_id = space_id.clone();
        radio_row(id, label, choice == mode).on_click(cx.listener(move |this, _, _, _| {
            this.client.notifications(NotificationCommand::SetSpace {
                space_id: space_id.clone(),
                mode: Some(choice),
            })
        }))
    });
    let clock_24h = cx.global::<Settings>().clock_24h;
    let mute = |id: &'static str, label: &'static str, hours: Option<i64>| {
        let space_id = space_id.clone();
        plain_row(id, label, SharedString::default(), false).on_click(cx.listener(
            move |this, _, _, cx| {
                this.client.notifications(NotificationCommand::Mute {
                    id: space_id.clone(),
                    until_ms: hours.and_then(hours_from_now),
                });
                this.close_popover(cx);
            },
        ))
    };
    let rows = match rules.muted_until.get(&space_id) {
        Some(until) => {
            let note = until.map_or_else(SharedString::default, |until| {
                let format = if clock_24h {
                    UNTIL_FORMAT_24
                } else {
                    UNTIL_FORMAT_12
                };
                format_time(until, format, &TimeZone::system())
            });
            vec![
                menu_row("space-unmute", false, theme::TEXT_SECONDARY)
                    .child(div().flex_1().child("Turn back on"))
                    .child(note_text(note))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.client
                            .notifications(NotificationCommand::Unmute(space_id.clone()))
                    })),
            ]
        }
        None => vec![
            mute("space-mute-hour", "Mute for 1 hour", Some(MUTE_HOURS)),
            mute("space-mute", "Mute until I turn it on", None),
        ],
    };
    swallow_clicks(popover("notifications-flyout"))
        .absolute()
        .left(px(FLYOUT_LEFT))
        .top(px(FLYOUT_TOP))
        .w(px(FLYOUT_WIDTH))
        .child(
            menu_rows()
                .children(choices)
                .child(divider())
                .children(rows),
        )
        .into_any_element()
}

fn hours_from_now(hours: i64) -> Option<u64> {
    let until = Timestamp::now().checked_add(hours.hours()).ok()?;
    u64::try_from(until.as_millisecond()).ok()
}
