use std::rc::Rc;

use crate::zoom::px;
use gpui::{Context, Entity, Focusable, FontWeight, Subscription, Window, div, prelude::*, rgb};
use kith_core::Client;

use crate::{
    input::{Submitted, TextInput},
    logo, theme,
    ui::{ButtonKind, button},
};

const WIDTH: f32 = 420.0;
const GAP: f32 = 16.0;
const BUTTON_GAP: f32 = 8.0;
const MARK_SIZE: f32 = 48.0;
const BUSY_OPACITY: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Asking { wrong: bool },
    Opening,
    Forgetting,
}

pub struct UnlockView {
    client: Rc<Client>,
    password: Entity<TextInput>,
    stage: Stage,
    _submitted: Subscription,
}

impl UnlockView {
    pub fn new(client: Rc<Client>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let password = cx.new(|cx| TextInput::new("App password", true, cx));
        let submitted = cx.subscribe(&password, |this, _, _: &Submitted, cx| this.unlock(cx));
        let focus = password.focus_handle(cx);
        window.focus(&focus, cx);
        Self {
            client,
            password,
            stage: Stage::Asking { wrong: false },
            _submitted: submitted,
        }
    }

    pub fn refused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Asking { wrong: true };
        self.password
            .update(cx, |password, cx| password.clear(window, cx));
        cx.notify();
    }

    fn unlock(&mut self, cx: &mut Context<Self>) {
        let password = self.password.read(cx).text().to_owned();
        if self.stage == Stage::Opening || password.is_empty() {
            return;
        }
        self.stage = Stage::Opening;
        self.client.unlock_storage(password);
        cx.notify();
    }

    fn show(&mut self, stage: Stage, cx: &mut Context<Self>) {
        self.stage = stage;
        cx.notify();
    }

    fn render_asking(&self, cx: &mut Context<Self>) -> gpui::Div {
        let busy = self.stage == Stage::Opening;
        column()
            .child(hint("Enter your app password to open your account."))
            .child(self.password.clone())
            .when(self.stage == Stage::Asking { wrong: true }, |this| {
                this.child(
                    div()
                        .text_color(rgb(theme::ERROR))
                        .child("That is not the right password. Try again."),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(BUTTON_GAP))
                    .child(
                        button(
                            "unlock",
                            if busy { "Opening" } else { "Unlock" },
                            ButtonKind::Primary,
                        )
                        .when(busy, |this| this.opacity(BUSY_OPACITY).cursor_default())
                        .on_click(cx.listener(|this, _, _, cx| this.unlock(cx))),
                    )
                    .when(!busy, |this| {
                        this.child(button("forgot", "Forgot it", ButtonKind::Quiet).on_click(
                            cx.listener(|this, _, _, cx| this.show(Stage::Forgetting, cx)),
                        ))
                    }),
            )
    }

    fn render_forgetting(&self, cx: &mut Context<Self>) -> gpui::Div {
        column()
            .child(hint("Nobody can recover this password. You can remove the saved logins from this computer and log in again. Your account and its messages stay on your homeserver. You need your recovery key or another device to read encrypted ones."))
            .child(
                div()
                    .flex()
                    .gap(px(BUTTON_GAP))
                    .child(
                        button("forget", "Remove the logins", ButtonKind::Danger).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.client.forget_locked_storage();
                                this.show(Stage::Opening, cx);
                            }),
                        ),
                    )
                    .child(
                        button("keep", "Go back", ButtonKind::Quiet).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.show(Stage::Asking { wrong: false }, cx);
                                let focus = this.password.focus_handle(cx);
                                window.focus(&focus, cx);
                            },
                        )),
                    ),
            )
    }
}

fn column() -> gpui::Div {
    div().flex().flex_col().w_full().gap(px(GAP))
}

fn hint(text: &'static str) -> gpui::Div {
    div()
        .whitespace_normal()
        .text_color(rgb(theme::MUTED))
        .child(text)
}

impl Render for UnlockView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, body) = match self.stage {
            Stage::Forgetting => ("Forgot your app password?", self.render_forgetting(cx)),
            _ => ("Kith is locked", self.render_asking(cx)),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(GAP))
                    .w(px(WIDTH))
                    .max_w_full()
                    .child(logo::mark(MARK_SIZE))
                    .child(
                        div()
                            .text_size(px(theme::PAGE_TITLE_TEXT_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_BRIGHT))
                            .child(title),
                    )
                    .child(body),
            )
    }
}
