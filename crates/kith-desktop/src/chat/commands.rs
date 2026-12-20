use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, rgb};
use kith_core::{
    CommandAction, MembershipChange, Moderation, ProfileCommand, SUGGESTION_LIMIT, ServerCommand,
    SlashCommand, command_query, matching_commands,
};

use crate::{emoji::Completion, theme};

use super::{
    ChatView, Compose, join,
    mention::Suggestion,
    menu::{Confirm, ConfirmAction},
    reason::Ask,
    rights::Right,
};

pub fn render_command(command: &SlashCommand) -> [AnyElement; 2] {
    [
        div()
            .flex_none()
            .text_color(rgb(theme::TEXT_BRIGHT))
            .child(SharedString::new_static(command.name))
            .child(
                div()
                    .text_color(rgb(theme::MUTED))
                    .child(SharedString::new_static(command.usage)),
            )
            .flex()
            .gap(px(theme::SMALL_TEXT_SIZE / 2.0))
            .into_any_element(),
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::MUTED))
            .child(SharedString::new_static(command.description))
            .into_any_element(),
    ]
}

fn needed(command: &str) -> Option<Right> {
    Some(match command {
        "poll" => |rights| rights.send_polls,
        "topic" => |rights| rights.set_topic,
        "invite" => |rights| rights.invite,
        "kick" => |rights| rights.kick,
        "ban" => |rights| rights.ban,
        "unban" => |rights| rights.unban,
        _ => return None,
    })
}

impl ChatView {
    fn may_use(&self, command: &str) -> bool {
        needed(command).is_none_or(|right| self.may_here(right))
    }

    pub fn may_run(&self, body: &str) -> bool {
        let name = body.split_whitespace().next().unwrap_or_default();
        self.may_use(name.trim_start_matches('/'))
    }

    pub fn command_completion(&self, text: &str, cursor: usize) -> Option<Completion<Suggestion>> {
        let (range, query) = command_query(text, cursor)?;
        let items: Vec<Suggestion> = matching_commands(query)
            .filter(|command| self.may_use(command.name))
            .take(SUGGESTION_LIMIT)
            .map(Suggestion::Command)
            .collect();
        (!items.is_empty()).then(|| Completion {
            range,
            items,
            selected: 0,
        })
    }

    pub fn run_command(
        &mut self,
        action: CommandAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(room) = self.open_room.as_ref() else {
            return false;
        };
        let (room_id, room_name) = (room.id.clone(), room.name.clone());
        match action {
            CommandAction::Emote(_) | CommandAction::RandomGif(_) if self.composing_in_thread() => {
                return self.command_failed("This command doesn't work in threads yet.", cx);
            }
            CommandAction::Poll(_) => {}
            CommandAction::Emote(body) => self.client.send_emote(body),
            CommandAction::Text(body) => {
                let reply = match std::mem::replace(&mut self.compose, Compose::New) {
                    Compose::Reply { id, .. } => Some(id),
                    _ => None,
                };
                self.send_text(body, reply, Vec::new());
            }
            CommandAction::RandomGif(tag) => {
                if !self
                    .gifs
                    .update(cx, |gifs, cx| gifs.send_random_favorite(&tag, cx))
                {
                    return self.command_failed("No favorite GIF matches that tag.", cx);
                }
            }
            CommandAction::Topic(topic) => self
                .client
                .server(ServerCommand::SetTopic { room_id, topic }),
            CommandAction::Nick(name) => self.client.profile(ProfileCommand::SetName(name)),
            CommandAction::Invite(user_id) => self.client.server(ServerCommand::Invite {
                room_id,
                user_ids: vec![user_id],
            }),
            CommandAction::Direct(user_id) => self
                .client
                .change_membership(MembershipChange::StartDirect(user_id.to_string())),
            CommandAction::Join(address) => match join::change_for(&address) {
                Some(MembershipChange::JoinAddress(_)) => {
                    self.join_in_background(address.into(), cx)
                }
                _ => {
                    return self.command_failed(
                        "Use a room address like #matrix:matrix.org or a matrix.to link.",
                        cx,
                    );
                }
            },
            CommandAction::Leave => {
                self.confirm = Some(Confirm {
                    title: format!("Leave {room_name}?").into(),
                    hint: "You can join again later if the room is open to you.",
                    button: "Leave",
                    action: ConfirmAction::Membership(MembershipChange::Leave(room_id)),
                })
            }
            CommandAction::Kick(user_id) => {
                let name = user_id.clone().into();
                self.ask_reason(
                    Ask::Moderate {
                        room_id,
                        user_id,
                        name,
                        moderation: Moderation::Kick,
                    },
                    window,
                    cx,
                )
            }
            CommandAction::Ban(user_id) => {
                let name = user_id.clone().into();
                self.ask_reason(
                    Ask::Moderate {
                        room_id,
                        user_id,
                        name,
                        moderation: Moderation::Ban,
                    },
                    window,
                    cx,
                )
            }
            CommandAction::Unban(user_id) => self.client.server(ServerCommand::Moderate {
                room_id,
                user_id,
                moderation: Moderation::Unban,
                reason: None,
            }),
        }
        true
    }

    pub fn command_failed(
        &mut self,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.composer_error = Some(message.into());
        cx.notify();
        false
    }
}
