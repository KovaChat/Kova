use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Entity, Focusable, SharedString, Subscription, Window, div, prelude::*,
};
use kova_core::{MessageId, Moderation, ReportTarget, RoomCommand, ServerCommand};

use crate::{
    input::{Submitted, TextInput},
    ui::{ButtonKind, button},
};

use super::{ChatView, dialog};

const GAP: f32 = 8.0;
const OPTIONAL: &str = "Reason, if you want to give one";
const REQUIRED: &str = "What is wrong?";

pub enum Ask {
    Moderate {
        room_id: Arc<str>,
        user_id: Arc<str>,
        name: SharedString,
        moderation: Moderation,
    },
    Delete(MessageId),
    Report {
        target: ReportTarget,
        name: SharedString,
    },
}

pub struct ReasonDialog {
    ask: Ask,
    reason: Entity<TextInput>,
    _subscription: Subscription,
}

impl Ask {
    fn text(&self) -> (SharedString, &'static str, &'static str) {
        match self {
            Self::Moderate {
                name,
                moderation: Moderation::Ban,
                ..
            } => (
                format!("Ban {name}?").into(),
                "Ban",
                "They can't join again until someone unbans them.",
            ),
            Self::Moderate { name, .. } => (
                format!("Remove {name}?").into(),
                "Remove",
                "They can join again if the room is open to them or someone invites them.",
            ),
            Self::Delete(_) => (
                "Delete this message?".into(),
                "Delete",
                "It is deleted for everyone, and this can't be undone.",
            ),
            Self::Report { name, .. } => (
                format!("Report {name}?").into(),
                "Report",
                "The report goes to the admins of your homeserver, with the reason you give.",
            ),
        }
    }

    fn needs_reason(&self) -> bool {
        matches!(self, Self::Report { .. })
    }
}

impl ChatView {
    pub fn ask_reason(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = if ask.needs_reason() {
            REQUIRED
        } else {
            OPTIONAL
        };
        let reason = cx.new(|cx| TextInput::new(placeholder, false, cx));
        let focus = reason.focus_handle(cx);
        window.focus(&focus, cx);
        let subscription =
            cx.subscribe(&reason, |this, _, _: &Submitted, cx| this.accept_reason(cx));
        self.reason = Some(ReasonDialog {
            ask,
            reason,
            _subscription: subscription,
        });
        self.refocus_composer = false;
        cx.notify();
    }

    fn accept_reason(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = &self.reason else {
            return;
        };
        let reason = dialog.reason.read(cx).text().trim().to_owned();
        if reason.is_empty() && dialog.ask.needs_reason() {
            return;
        }
        let Some(dialog) = self.reason.take() else {
            return;
        };
        let optional = Some(reason.clone()).filter(|reason| !reason.is_empty());
        match dialog.ask {
            Ask::Moderate {
                room_id,
                user_id,
                moderation,
                ..
            } => {
                if !self.moderate_in_panel(&room_id, &user_id, moderation, &optional) {
                    self.client.server(ServerCommand::Moderate {
                        room_id,
                        user_id,
                        moderation,
                        reason: optional,
                    });
                }
            }
            Ask::Delete(id) => self.client.redact(id, optional),
            Ask::Report { target, .. } => self.client.room(RoomCommand::Report { target, reason }),
        }
        self.refocus_composer = true;
        cx.notify();
    }

    pub fn render_reason(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.reason.as_ref()?;
        let (title, accept, hint) = dialog.ask.text();
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .child(dialog.reason.clone())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .child(
                        button("reason-cancel", "Cancel", ButtonKind::Quiet).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.close_dialogs(cx);
                            },
                        )),
                    )
                    .child(
                        button("reason-accept", accept, ButtonKind::Danger)
                            .on_click(cx.listener(|this, _, _, cx| this.accept_reason(cx))),
                    ),
            )
            .into_any_element();
        Some(dialog::render(title, body, hint.into(), cx))
    }
}
