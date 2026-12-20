use std::sync::Arc;

use gpui::{AnyElement, Context, prelude::*};
use kova_core::{ChannelKind, ServerCommand};

use crate::ui::{ButtonKind, button};

use super::{
    super::{ChatView, dialog},
    ServerDialog, Status, form,
};

pub enum Confirmation {
    DeleteChannel {
        space_id: Arc<str>,
        room_id: Arc<str>,
    },
    LeaveServer {
        space_id: Arc<str>,
    },
}

pub struct ConfirmDialog {
    confirmation: Confirmation,
    also_leave: bool,
    pub status: Status,
}

impl ConfirmDialog {
    pub fn delete(space_id: Arc<str>, room_id: Arc<str>) -> ServerDialog {
        Self::build(Confirmation::DeleteChannel { space_id, room_id })
    }

    pub fn leave(space_id: Arc<str>) -> ServerDialog {
        Self::build(Confirmation::LeaveServer { space_id })
    }

    fn build(confirmation: Confirmation) -> ServerDialog {
        ServerDialog::Confirm(Self {
            confirmation,
            also_leave: true,
            status: Status::idle(),
        })
    }

    pub fn leaves(&self) -> bool {
        matches!(self.confirmation, Confirmation::LeaveServer { .. })
    }

    pub fn render(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let allowed = match &self.confirmation {
            Confirmation::DeleteChannel { room_id, .. } => view.may_arrange(room_id),
            Confirmation::LeaveServer { .. } => true,
        };
        let (verb, target, toggle, action, hint) = match &self.confirmation {
            Confirmation::DeleteChannel { room_id, .. } if view.is_category(room_id) => (
                "Delete",
                room_id,
                "Also leave the category",
                "Delete",
                if !allowed {
                    "You need a higher role to delete categories."
                } else {
                    "The category and the rooms in it are gone from the space for everyone. People already in those rooms keep them."
                },
            ),
            Confirmation::DeleteChannel { room_id, .. } => (
                "Delete",
                room_id,
                "Also leave the room",
                "Delete",
                if !allowed {
                    "You need a higher role to delete rooms."
                } else {
                    "The room is removed from the space for everyone. Its messages stay with the people already in it."
                },
            ),
            Confirmation::LeaveServer { space_id } => (
                "Leave",
                space_id,
                "Also leave all of its rooms",
                "Leave",
                "You can join again later if the space is public or someone invites you.",
            ),
        };
        let body = form::body(vec![
            Some(form::toggle(
                "confirm-also",
                toggle,
                self.also_leave,
                !self.status.busy,
                |this| {
                    if let Some(ServerDialog::Confirm(dialog)) = &mut this.server.dialog {
                        dialog.also_leave = !dialog.also_leave;
                    }
                },
                cx,
            )),
            form::error(self.status.error.as_ref()),
            Some(form::actions(vec![
                cancel("confirm-cancel", cx),
                form::enable(
                    button("confirm-submit", action, ButtonKind::Danger),
                    allowed && !self.status.busy,
                    Box::new(|this, _, cx| this.submit_confirm(cx)),
                    cx,
                )
                .into_any_element(),
            ])),
        ]);
        dialog::render(
            format!("{verb} {}?", view.room_title(target)),
            body,
            hint.into(),
            cx,
        )
    }
}

fn cancel(id: &'static str, cx: &mut Context<ChatView>) -> AnyElement {
    form::cancel(id, "Cancel", cx)
}

impl ChatView {
    fn is_category(&self, room_id: &str) -> bool {
        self.channels
            .iter()
            .any(|channel| *channel.id == *room_id && channel.kind == ChannelKind::Category)
    }

    fn submit_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(ServerDialog::Confirm(dialog)) = &self.server.dialog else {
            return;
        };
        let command = match &dialog.confirmation {
            Confirmation::DeleteChannel { space_id, room_id } => ServerCommand::DeleteChannel {
                space_id: space_id.clone(),
                room_id: room_id.clone(),
                leave: dialog.also_leave,
            },
            Confirmation::LeaveServer { space_id } => ServerCommand::LeaveServer {
                space_id: space_id.clone(),
                leave_channels: dialog.also_leave,
            },
        };
        self.send_server(command);
        cx.notify();
    }
}
