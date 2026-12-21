use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, SharedString,
    Subscription, Window, div, prelude::*, rgb,
};
use kova_core::{Bridge, BridgeChoice, BridgeCommand, BridgeStep, Client};

use crate::{
    input::{Submitted, TextInput},
    skeleton, theme,
    ui::{ButtonKind, button, dialog, dialog_layer, qr_code},
    zoom::px,
};

const GAP: f32 = 8.0;
const CODE_SIZE: f32 = 32.0;

pub struct BridgeClosed;

pub struct BridgeLoginDialog {
    client: Rc<Client>,
    bridge: Bridge,
    step: Option<BridgeStep>,
    answer: Entity<TextInput>,
    secret: Entity<TextInput>,
    focus: FocusHandle,
    wants_focus: bool,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<BridgeClosed> for BridgeLoginDialog {}

impl BridgeLoginDialog {
    pub fn new(
        client: Rc<Client>,
        bridge: Bridge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let answer = cx.new(|cx| TextInput::new("Your answer", false, cx));
        let secret = cx.new(|cx| TextInput::new("Your answer", true, cx));
        let subscriptions = [&answer, &secret].map(|input| {
            cx.subscribe_in(input, window, |this, _, _: &Submitted, window, cx| {
                this.submit(window, cx)
            })
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            client,
            bridge,
            step: None,
            answer,
            secret,
            focus,
            wants_focus: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn show(&mut self, network: &str, step: BridgeStep, cx: &mut Context<Self>) {
        if self.step.is_some() && &*self.bridge.network == network {
            self.wants_focus = matches!(step, BridgeStep::Ask { .. });
            self.step = Some(step);
            cx.notify();
        }
    }

    fn connect(&mut self, method: &str, cx: &mut Context<Self>) {
        self.client.bridges(BridgeCommand::Connect {
            network: self.bridge.network.clone(),
            method: method.to_owned(),
        });
        self.step = Some(BridgeStep::Working);
        cx.notify();
    }

    fn input(&self) -> &Entity<TextInput> {
        match self.step {
            Some(BridgeStep::Ask { secret: true, .. }) => &self.secret,
            _ => &self.answer,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.input().clone();
        let text = input.read(cx).text().trim().to_owned();
        if !text.is_empty() {
            input.update(cx, |input, cx| input.clear(window, cx));
            self.send(text, window, cx);
        }
    }

    fn send(&mut self, answer: String, window: &mut Window, cx: &mut Context<Self>) {
        self.client.bridges(BridgeCommand::Answer(answer));
        self.step = Some(BridgeStep::Working);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn text(&self) -> (SharedString, SharedString) {
        let name = &self.bridge.name;
        let connect = SharedString::from(format!("Connect {name}"));
        match &self.step {
            None => {
                let warning = self.bridge.warning.as_deref().unwrap_or_default();
                let hint = format!("{warning} How do you want to log in to {name}?");
                (connect, hint.trim().to_owned().into())
            }
            Some(BridgeStep::Working) => (connect, "This can take a minute.".into()),
            Some(BridgeStep::Scan { hint, .. } | BridgeStep::ShowCode { hint, .. }) => {
                (connect, hint.into())
            }
            Some(BridgeStep::Ask { title, hint, .. }) => (title.into(), hint.into()),
            Some(BridgeStep::Connected) => (
                format!("{name} is connected").into(),
                "Your chats show up in Kova over the next minutes.".into(),
            ),
            Some(BridgeStep::Failed(reason)) => ("That didn't work".into(), reason.into()),
        }
    }

    fn body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let centered = div().flex().justify_center();
        Some(match self.step.as_ref()? {
            BridgeStep::Working => centered.child(skeleton::spinner(cx)).into_any_element(),
            BridgeStep::Scan { image, .. } => centered.child(qr_code(image)).into_any_element(),
            BridgeStep::ShowCode { code, .. } => centered
                .text_size(px(CODE_SIZE))
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(code.to_string())
                .into_any_element(),
            BridgeStep::Ask { choices, .. } if choices.is_empty() => {
                self.input().clone().into_any_element()
            }
            BridgeStep::Ask { choices, .. } => render_choices(choices, cx).into_any_element(),
            BridgeStep::Connected | BridgeStep::Failed(_) => return None,
        })
    }

    fn buttons(&self, cx: &mut Context<Self>) -> Div {
        let ended = matches!(
            self.step,
            Some(BridgeStep::Connected | BridgeStep::Failed(_))
        );
        let asks =
            matches!(&self.step, Some(BridgeStep::Ask { choices, .. }) if choices.is_empty());
        let (label, kind) = if ended {
            ("Close", ButtonKind::Primary)
        } else {
            ("Cancel", ButtonKind::Quiet)
        };
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(GAP))
            .child(
                button("bridge-close", label, kind)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(BridgeClosed))),
            )
            .when(self.step.is_none(), |this| {
                this.children(self.bridge.methods.iter().map(|method| {
                    button(method.id, method.label, ButtonKind::Primary)
                        .on_click(cx.listener(|this, _, _, cx| this.connect(method.id, cx)))
                }))
            })
            .when(asks, |this| {
                this.child(
                    button("bridge-answer", "Continue", ButtonKind::Primary)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                )
            })
    }
}

fn render_choices(choices: &[BridgeChoice], cx: &mut Context<BridgeLoginDialog>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .children(choices.iter().enumerate().map(|(index, choice)| {
            let value: Arc<str> = choice.value.clone();
            button(
                ("bridge-choice", index),
                choice.label.to_string(),
                ButtonKind::Plain,
            )
            .on_click(
                cx.listener(move |this, _, window, cx| this.send(value.to_string(), window, cx)),
            )
        }))
}

impl Render for BridgeLoginDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.wants_focus) {
            window.focus(&self.input().focus_handle(cx), cx);
        }
        let (title, hint) = self.text();
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .children(self.body(cx))
            .child(self.buttons(cx))
            .into_any_element();
        dialog_layer("bridge-backdrop")
            .track_focus(&self.focus)
            .child(dialog(title, hint, body))
    }
}
