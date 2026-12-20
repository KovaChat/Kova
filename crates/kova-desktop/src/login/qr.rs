use std::rc::Rc;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, SharedString,
    Subscription, Window, div, prelude::*, rgb,
};
use kova_core::{Client, QrImage, QrLoginCommand, QrLoginEvent};

use crate::{
    errors,
    input::{Submitted, TextInput},
    theme,
    ui::{ButtonKind, button, dialog, dialog_layer, qr_code},
};

use super::{CancelAuth, auth::AUTH_CONTEXT};

const GAP: f32 = 16.0;
const CODE_SIZE: f32 = 32.0;
const CODE_INPUT_WIDTH: f32 = 120.0;

pub struct QrClosed;

enum Step {
    Code(QrImage),
    EnterCheckCode,
    ShowCheckCode(SharedString),
    Approve,
    UserCode(SharedString),
    MovingKeys,
    Done,
    Failed(SharedString),
}

pub struct QrDialog {
    client: Rc<Client>,
    joins: bool,
    step: Step,
    check_code: Entity<TextInput>,
    focus: FocusHandle,
    _subscription: Subscription,
}

impl EventEmitter<QrClosed> for QrDialog {}

impl QrDialog {
    pub fn new(
        client: Rc<Client>,
        joins: bool,
        event: QrLoginEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let check_code = cx.new(|cx| TextInput::new("00", false, cx));
        let subscription = cx.subscribe(&check_code, |this, _, _: &Submitted, cx| this.confirm(cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut dialog = Self {
            client,
            joins,
            step: Step::MovingKeys,
            check_code,
            focus,
            _subscription: subscription,
        };
        dialog.handle(event, window, cx);
        dialog
    }

    pub fn handle(&mut self, event: QrLoginEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.step = match event {
            QrLoginEvent::Code(image) => Step::Code(image),
            QrLoginEvent::EnterCheckCode => {
                window.focus(&self.check_code.focus_handle(cx), cx);
                Step::EnterCheckCode
            }
            QrLoginEvent::ShowCheckCode(code) => Step::ShowCheckCode(code.into()),
            QrLoginEvent::Approve(url) => {
                cx.open_url(&url);
                Step::Approve
            }
            QrLoginEvent::UserCode(code) => Step::UserCode(code.into()),
            QrLoginEvent::MovingKeys => Step::MovingKeys,
            QrLoginEvent::Done => Step::Done,
            QrLoginEvent::Failed(error) => Step::Failed(errors::sentence(&error)),
        };
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if self.joins {
            self.client.cancel_login();
        } else {
            self.client.qr_login(QrLoginCommand::Cancel);
        }
        cx.emit(QrClosed);
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        match self.step {
            Step::EnterCheckCode => {
                let Ok(code) = self.check_code.read(cx).text().trim().parse() else {
                    return;
                };
                self.client.qr_login(QrLoginCommand::EnterCheckCode(code));
                self.step = Step::MovingKeys;
                cx.notify();
            }
            Step::Approve => {
                self.client.qr_login(QrLoginCommand::Continue);
                self.step = Step::MovingKeys;
                cx.notify();
            }
            _ => self.close(cx),
        }
    }

    fn text(&self) -> (&'static str, SharedString) {
        match &self.step {
            Step::Code(_) if self.joins => (
                "Log in with another device",
                "On a device where you are logged in, open its settings, choose to link a new device and scan this code.".into(),
            ),
            Step::Code(_) => (
                "Log in on another device",
                "Open Kova or Element X on the new device, choose to log in with a QR code and scan this code.".into(),
            ),
            Step::EnterCheckCode => (
                "Enter the number",
                "The other device shows two digits. They prove that nobody is between the two.".into(),
            ),
            Step::ShowCheckCode(_) => (
                "Compare the number",
                "Enter these two digits on the other device.".into(),
            ),
            Step::Approve => (
                "Approve in your browser",
                "Your homeserver asks if the new device may log in. If the page wants a code, enter the one the new device shows. Then continue here.".into(),
            ),
            Step::UserCode(_) => (
                "Approve on the other device",
                "A page opens in the browser there. Enter this code if it asks for one.".into(),
            ),
            Step::MovingKeys => (
                "Connecting",
                "Keep both devices open. This takes a few seconds.".into(),
            ),
            Step::Done => (
                "The other device is logged in",
                "It is verified and can read your encrypted messages.".into(),
            ),
            Step::Failed(reason) => ("That didn't work", reason.clone()),
        }
    }

    fn body(&self) -> Option<Div> {
        let centered = div().flex().justify_center();
        match &self.step {
            Step::Code(image) => Some(centered.child(qr_code(image))),
            Step::EnterCheckCode => {
                Some(centered.child(div().w(px(CODE_INPUT_WIDTH)).child(self.check_code.clone())))
            }
            Step::ShowCheckCode(code) | Step::UserCode(code) => Some(
                centered
                    .text_size(px(CODE_SIZE))
                    .text_color(rgb(theme::TEXT_BRIGHT))
                    .child(code.clone()),
            ),
            _ => None,
        }
    }

    fn buttons(&self, cx: &mut Context<Self>) -> Div {
        let accept = match self.step {
            Step::EnterCheckCode | Step::Approve => Some("Continue"),
            Step::Done | Step::Failed(_) => Some("Close"),
            _ => None,
        };
        let ends = matches!(self.step, Step::Done | Step::Failed(_));
        div()
            .flex()
            .justify_end()
            .gap(px(GAP / 2.0))
            .when(!ends, |this| {
                this.child(
                    button("qr-cancel", "Cancel", ButtonKind::Quiet)
                        .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
                )
            })
            .children(accept.map(|label| {
                button("qr-accept", label, ButtonKind::Primary)
                    .on_click(cx.listener(|this, _, _, cx| this.confirm(cx)))
            }))
    }
}

impl Render for QrDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, hint) = self.text();
        let body: AnyElement = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(self.body())
            .child(self.buttons(cx))
            .into_any_element();
        dialog_layer("qr-backdrop")
            .track_focus(&self.focus)
            .key_context(AUTH_CONTEXT)
            .on_action(cx.listener(|this, _: &CancelAuth, _, cx| this.close(cx)))
            .child(dialog(title, hint, body))
    }
}
