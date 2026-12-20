use std::rc::Rc;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, SharedString,
    Subscription, Window, div, prelude::*, rgb,
};
use kith_core::{AuthAnswer, AuthPrompt, AuthStage, Client};

use crate::{
    input::{Submitted, TextInput},
    theme,
    ui::{ButtonKind, button, dialog, dialog_layer},
};

use super::CancelAuth;

pub const AUTH_CONTEXT: &str = "Auth";
const GAP: f32 = 8.0;

pub struct Answered;

pub struct AuthDialog {
    client: Rc<Client>,
    prompt: AuthPrompt,
    input: Option<Entity<TextInput>>,
    answered: bool,
    focus: FocusHandle,
    _subscription: Option<Subscription>,
}

impl EventEmitter<Answered> for AuthDialog {}

impl AuthDialog {
    pub fn new(
        client: Rc<Client>,
        prompt: AuthPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = match prompt.stage {
            AuthStage::Password => Some(("Account password", true)),
            AuthStage::RegistrationToken => Some(("Registration token", false)),
            AuthStage::Email => Some(("Email address", false)),
            AuthStage::PhoneCode(_) => Some(("Code", false)),
            AuthStage::Terms(_) | AuthStage::EmailSent(_) | AuthStage::Browser(_) => None,
        }
        .map(|(placeholder, masked)| cx.new(|cx| TextInput::new(placeholder, masked, cx)));
        let subscription = input
            .as_ref()
            .map(|input| cx.subscribe(input, |this, _, _: &Submitted, cx| this.accept(cx)));
        let focus = cx.focus_handle();
        match &input {
            Some(input) => window.focus(&input.focus_handle(cx), cx),
            None => window.focus(&focus, cx),
        }
        Self {
            client,
            prompt,
            input,
            answered: false,
            focus,
            _subscription: subscription,
        }
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.answer(AuthAnswer::Cancel, cx);
    }

    fn answer(&mut self, answer: AuthAnswer, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.answered, true) {
            self.client.answer_auth(self.prompt.id, answer);
            cx.emit(Answered);
        }
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let answer = match &self.input {
            None => AuthAnswer::Continue,
            Some(input) => {
                let text = input.read(cx).text().trim().to_owned();
                if text.is_empty() {
                    return;
                }
                AuthAnswer::Text(text)
            }
        };
        self.answer(answer, cx);
    }

    fn text(&self) -> (&'static str, SharedString, &'static str) {
        let action = self.prompt.action;
        match &self.prompt.stage {
            AuthStage::Password => (
                "Enter your password",
                format!("Your homeserver asks for it to {action}. It is only sent there and never stored.").into(),
                "Confirm",
            ),
            AuthStage::RegistrationToken => (
                "Enter your token",
                "This homeserver only lets people join with a registration token from its admin.".into(),
                "Continue",
            ),
            AuthStage::Terms(_) => (
                "Read the terms",
                format!("The homeserver asks you to accept these before you can {action}.").into(),
                "I agree",
            ),
            AuthStage::Email => (
                "Enter your email address",
                "The homeserver sends a link there to check that it is yours.".into(),
                "Send the link",
            ),
            AuthStage::EmailSent(address) => (
                "Check your email",
                format!("Open the link we sent to {address}, then continue here.").into(),
                "Continue",
            ),
            AuthStage::PhoneCode(number) => (
                "Check your phone",
                format!("Enter the code we sent to {number}.").into(),
                "Continue",
            ),
            AuthStage::Browser(_) => (
                "Finish in your browser",
                format!("Your homeserver wants to confirm on its own page that you can {action}.").into(),
                "I'm done",
            ),
        }
    }

    fn render_links(&self) -> Vec<AnyElement> {
        let links: Vec<(String, String)> = match &self.prompt.stage {
            AuthStage::Terms(policies) => policies
                .iter()
                .map(|policy| (policy.name.to_string(), policy.url.to_string()))
                .collect(),
            AuthStage::Browser(url) => vec![("Open the page".to_owned(), url.to_string())],
            _ => Vec::new(),
        };
        links
            .into_iter()
            .enumerate()
            .map(|(index, (name, url))| {
                div()
                    .id(("auth-link", index))
                    .underline()
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .child(name)
                    .into_any_element()
            })
            .collect()
    }
}

impl Render for AuthDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, hint, accept) = self.text();
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .children(self.input.clone())
            .children(self.render_links())
            .children(self.prompt.problem.as_ref().map(|problem| {
                div()
                    .whitespace_normal()
                    .text_color(rgb(theme::ERROR))
                    .child(problem.to_string())
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .child(
                        button("auth-cancel", "Cancel", ButtonKind::Quiet)
                            .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                    )
                    .child(
                        button("auth-accept", accept, ButtonKind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| this.accept(cx))),
                    ),
            )
            .into_any_element();
        dialog_layer("auth-backdrop")
            .track_focus(&self.focus)
            .key_context(AUTH_CONTEXT)
            .on_action(cx.listener(|this, _: &CancelAuth, _, cx| this.cancel(cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if this.input.is_none() && event.keystroke.key == "enter" {
                    this.accept(cx);
                }
            }))
            .child(dialog(title, hint, body))
    }
}
