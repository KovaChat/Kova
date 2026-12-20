use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, ClipboardItem, Context, Pixels, Point, SharedString, Window, div, prelude::*,
};
use kova_core::{
    Emoji, Gif, GifCommand, MediaPreviewCommand, MembershipChange, MessageId, Moderation,
    NotificationCommand, NotificationMode, PollCommand, ReportTarget, RoomCommand,
    RoomMediaPreviews, RoomPlace, RoomSummary, SecurityCommand,
};

use crate::{
    avatar::Avatar,
    emoji::CopySource,
    gifs::ChosenGif,
    ui::{ButtonKind, button},
};

use super::super::{ChatView, dialog, reason::Ask, server::ServerAction, timeline::Row};

const GAP: f32 = 8.0;

pub enum MenuAction {
    JumpToDate(Arc<str>),
    MuteForMe(Arc<str>),
    WatchStream {
        device: Arc<str>,
        watch: bool,
    },
    Reply(MessageId),
    OpenThread(Arc<str>),
    Edit(MessageId),
    Delete(MessageId),
    Report {
        target: ReportTarget,
        name: SharedString,
    },
    Source(MessageId),
    MarkUnread(Arc<str>),
    SetPlace {
        room_id: Arc<str>,
        place: RoomPlace,
    },
    Link {
        room_id: Arc<str>,
        event_id: Option<Arc<str>>,
    },
    Pin(MessageId, bool),
    React(MessageId, Emoji),
    Copy(SharedString),
    Quote(MessageId),
    Forward(MessageId),
    SetIgnored {
        user_id: Arc<str>,
        ignored: bool,
    },
    MarkRead(Vec<Arc<str>>),
    JoinVoice {
        room_id: Arc<str>,
        name: SharedString,
        position: Point<Pixels>,
    },
    Sound(super::sound::SoundAction),
    ForgetTransfer(Arc<str>),
    LeaveVoice,
    Mention {
        user_id: Arc<str>,
        name: SharedString,
    },
    Message(Arc<str>),
    Profile {
        user_id: Arc<str>,
        position: Point<Pixels>,
    },
    ServerProfile {
        space_id: Arc<str>,
        name: SharedString,
        position: Point<Pixels>,
    },
    Verify(Arc<str>),
    Nickname {
        user_id: Arc<str>,
        name: SharedString,
        position: Point<Pixels>,
    },
    RemoveNickname(Arc<str>),
    Moderate {
        room_id: Arc<str>,
        user_id: Arc<str>,
        name: SharedString,
        moderation: Moderation,
    },
    Confirm(Confirm),
    Server(ServerAction),
    CopyEmoji(CopySource),
    NotificationMenu {
        room_ids: Vec<Arc<str>>,
        position: Point<Pixels>,
    },
    SetNotifications {
        room_ids: Vec<Arc<str>>,
        mode: Option<NotificationMode>,
    },
    PreviewsMenu {
        room_id: Arc<str>,
        position: Point<Pixels>,
    },
    SetPreviews {
        room_id: Arc<str>,
        previews: RoomMediaPreviews,
    },
    ShowMedia(MessageId, bool),
    MoveMenu {
        space_id: Arc<str>,
        room_id: Arc<str>,
        position: Point<Pixels>,
    },
}

pub struct Confirm {
    pub title: SharedString,
    pub hint: &'static str,
    pub button: &'static str,
    pub action: ConfirmAction,
}

pub enum ConfirmAction {
    Membership(MembershipChange),
    SignOut,
    ResetEncryption,
    Upgrade {
        room_id: Arc<str>,
        version: String,
    },
    Forward {
        id: MessageId,
        room_id: Arc<str>,
    },
    SendGif {
        gif: Box<Gif>,
        query: String,
        thread_id: Option<Arc<str>>,
    },
    EndPoll(MessageId),
}

fn leave_encryption(title: &'static str, button: &'static str, action: ConfirmAction) -> Confirm {
    Confirm {
        title: title.into(),
        hint: "That room is not encrypted. The homeserver and everyone in it can read this.",
        button,
        action,
    }
}

impl ChatView {
    pub fn run_menu_action(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            MenuAction::Reply(id) => {
                if let Some(index) = self.row_index(&id) {
                    self.start_reply(index, window, cx);
                }
            }
            MenuAction::OpenThread(root_id) => self.open_thread(root_id, window, cx),
            MenuAction::Edit(id) => {
                if let Some(index) = self.row_index(&id) {
                    self.start_edit(index, window, cx);
                }
            }
            MenuAction::Delete(id) => self.ask_reason(Ask::Delete(id), window, cx),
            MenuAction::Report { target, name } => {
                self.ask_reason(Ask::Report { target, name }, window, cx)
            }
            MenuAction::Source(id) => self.show_source(id, cx),
            MenuAction::MarkUnread(room_id) => self.client.room(RoomCommand::SetMarkedUnread {
                room_id,
                unread: true,
            }),
            MenuAction::SetPlace { room_id, place } => {
                self.client.room(RoomCommand::SetPlace { room_id, place })
            }
            MenuAction::Link { room_id, event_id } => self
                .client
                .room(RoomCommand::MakeLink { room_id, event_id }),
            MenuAction::Pin(id, pinned) => self.client.pin(id, pinned),
            MenuAction::React(id, emoji) => self.client.react(id, emoji),
            MenuAction::Copy(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()))
            }
            MenuAction::Quote(id) => self.make_quote(&id, cx),
            MenuAction::Forward(id) => self.open_forward(id, window, cx),
            MenuAction::SetIgnored { user_id, ignored } => {
                self.client.set_ignored(user_id, ignored)
            }
            MenuAction::MarkRead(room_ids) => self
                .client
                .change_membership(MembershipChange::MarkRead(room_ids)),
            MenuAction::JoinVoice {
                room_id,
                name,
                position,
            } => {
                let room = self.rooms.iter().find(|room| room.id == room_id);
                let members = room
                    .map(|room| room.call_members.clone())
                    .unwrap_or_default();
                self.call.update(cx, |call, cx| {
                    call.join(room_id, name, members, position, cx)
                })
            }
            MenuAction::ForgetTransfer(id) => self.forget_transfer(id, cx),
            MenuAction::Sound(action) => self.run_sound_action(action, window, cx),
            MenuAction::LeaveVoice => self.client.leave_call(),
            MenuAction::Mention { user_id, name } => self.mention_user(&user_id, &name, window, cx),
            MenuAction::Message(user_id) => self
                .client
                .change_membership(MembershipChange::StartDirect(user_id.to_string())),
            MenuAction::Verify(user_id) => {
                self.client.security(SecurityCommand::VerifyUser(user_id))
            }
            MenuAction::Nickname {
                user_id,
                name,
                position,
            } => {
                let seed = self
                    .find_member(&user_id)
                    .is_none()
                    .then(|| (name, Avatar::new(&user_id, None)));
                self.open_profile(user_id.clone(), seed, position, window, cx);
                crate::profile::edit_nickname(user_id, window, cx);
            }
            MenuAction::MuteForMe(user_id) => crate::call::volumes::toggle_muted(&user_id, cx),
            MenuAction::WatchStream { device, watch } => self.client.watch_stream(device, watch),
            MenuAction::RemoveNickname(user_id) => self.client.set_nickname(user_id, None),
            MenuAction::Moderate {
                room_id,
                user_id,
                name,
                moderation,
            } => self.ask_reason(
                Ask::Moderate {
                    room_id,
                    user_id,
                    name,
                    moderation,
                },
                window,
                cx,
            ),
            MenuAction::Confirm(confirm) => {
                self.confirm = Some(confirm);
                cx.notify();
            }
            MenuAction::Server(action) => self.server_action(action, window, cx),
            MenuAction::CopyEmoji(source) => {
                crate::emoji::copy_to_pack(source, window, cx);
                self.refocus_composer = false;
            }
            MenuAction::Profile { user_id, position } => {
                self.open_profile(user_id, None, position, window, cx)
            }
            MenuAction::NotificationMenu { room_ids, position } => {
                self.open_notification_menu(room_ids, position, window, cx)
            }
            MenuAction::SetNotifications { room_ids, mode } => self
                .client
                .notifications(NotificationCommand::SetRooms { room_ids, mode }),
            MenuAction::PreviewsMenu { room_id, position } => {
                self.open_previews_menu(&room_id, position, window, cx)
            }
            MenuAction::JumpToDate(room_id) => self.ask_date(room_id, window, cx),
            MenuAction::SetPreviews { room_id, previews } => self
                .client
                .media_previews(MediaPreviewCommand::SetRoom { room_id, previews }),
            MenuAction::ShowMedia(id, show) => self.show_media(id, show),
            MenuAction::MoveMenu {
                space_id,
                room_id,
                position,
            } => self.open_move_menu(space_id, room_id, position, window, cx),
            MenuAction::ServerProfile {
                space_id,
                name,
                position,
            } => {
                crate::profile::open_server_profile(space_id, name, position, window, cx);
                self.refocus_composer = false;
                cx.notify();
            }
        }
    }

    pub fn row_index(&self, id: &MessageId) -> Option<usize> {
        let main = || {
            self.rows
                .iter()
                .position(|row| matches!(row, Row::Message(message) if &message.id == id))
        };
        if self.composing_in_thread() {
            self.thread_row_index(id).or_else(main)
        } else {
            main().or_else(|| self.thread_row_index(id))
        }
    }

    pub fn forward(&mut self, id: MessageId, room_id: Arc<str>) {
        let encrypted = |room: &RoomSummary| room.encrypted;
        let leaves_encryption = self.open_room.as_ref().is_some_and(encrypted)
            && !self
                .rooms
                .iter()
                .find(|room| room.id == room_id)
                .is_some_and(encrypted);
        if leaves_encryption {
            self.confirm = Some(leave_encryption(
                "Forward to a room without encryption?",
                "Forward",
                ConfirmAction::Forward { id, room_id },
            ));
        } else {
            self.client.forward(id, room_id);
        }
    }

    pub fn ask_end_poll(&mut self, id: MessageId, cx: &mut Context<Self>) {
        self.confirm = Some(Confirm {
            title: "End this poll?".into(),
            hint: "Nobody can vote anymore, and everyone sees the results.",
            button: "End poll",
            action: ConfirmAction::EndPoll(id),
        });
        cx.notify();
    }

    pub fn send_gif(&mut self, chosen: &ChosenGif, cx: &mut Context<Self>) {
        let (gif, query) = (chosen.gif.clone(), chosen.query.clone());
        let thread_id = self.active_thread();
        let encrypted = self.open_room.as_ref().is_some_and(|room| room.encrypted);
        if encrypted || !gif.is_on_this_device_only() {
            self.client.gifs(GifCommand::Send {
                gif,
                query,
                thread_id,
            });
        } else {
            self.confirm = Some(leave_encryption(
                "Send to a room without encryption?",
                "Send",
                ConfirmAction::SendGif {
                    gif: Box::new(gif),
                    query,
                    thread_id,
                },
            ));
            cx.notify();
        }
    }

    fn accept_confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(confirm) = self.confirm.take() {
            match confirm.action {
                ConfirmAction::Membership(change) => self.client.change_membership(change),
                ConfirmAction::SignOut => self.client.logout(),
                ConfirmAction::Upgrade { room_id, version } => {
                    self.client.room(RoomCommand::Upgrade { room_id, version })
                }
                ConfirmAction::Forward { id, room_id } => self.client.forward(id, room_id),
                ConfirmAction::SendGif {
                    gif,
                    query,
                    thread_id,
                } => self.client.gifs(GifCommand::Send {
                    gif: *gif,
                    query,
                    thread_id,
                }),
                ConfirmAction::EndPoll(id) => self.client.poll(PollCommand::End(id)),
                ConfirmAction::ResetEncryption => self
                    .client
                    .security(SecurityCommand::ResetEncryption { password: None }),
            }
        }
        self.refocus_composer = self.server.dialog.is_none();
        cx.notify();
    }

    pub fn render_confirm(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let confirm = self.confirm.as_ref()?;
        let body = div()
            .flex()
            .justify_end()
            .gap(px(GAP))
            .child(
                button("confirm-cancel", "Cancel", ButtonKind::Quiet).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.close_dialogs(cx);
                    },
                )),
            )
            .child(
                button("confirm-accept", confirm.button, ButtonKind::Danger)
                    .on_click(cx.listener(|this, _, _, cx| this.accept_confirm(cx))),
            )
            .into_any_element();
        Some(dialog::render(
            confirm.title.clone(),
            body,
            confirm.hint.into(),
            cx,
        ))
    }
}
