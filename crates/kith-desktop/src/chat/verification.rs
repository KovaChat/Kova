use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use kith_core::{SecurityCommand, Verification, VerificationId, VerificationStage};

use crate::{
    icons, people, theme,
    ui::{ButtonKind, button},
};

use super::{
    ChatView, dialog,
    scan::{self, Scan},
};

const GAP: f32 = 8.0;
const BANNER_PADDING: f32 = 16.0;
const EMOJI_SIZE: f32 = 28.0;
const EMOJI_WIDTH: f32 = 72.0;
const ANOTHER_DEVICE: &str = "another device";

pub struct VerificationView {
    verification: Verification,
    title: SharedString,
    prompt: SharedString,
    pub scan: Option<Scan>,
    scanned: bool,
}

impl VerificationView {
    fn new(verification: Verification, person: &str) -> Self {
        let (title, prompt) = if verification.own {
            let device = match &verification.stage {
                VerificationStage::Incoming {
                    device: Some(device),
                } => device.as_ref(),
                _ => ANOTHER_DEVICE,
            };
            (
                "Verify your devices".into(),
                format!("Your other device, {device}, wants to verify.").into(),
            )
        } else {
            (
                format!("Verify {person}").into(),
                format!("{person} wants to verify you.").into(),
            )
        };
        Self {
            verification,
            title,
            prompt,
            scan: None,
            scanned: false,
        }
    }

    pub fn id(&self) -> &VerificationId {
        &self.verification.id
    }

    fn is_running(&self) -> bool {
        matches!(
            self.verification.stage,
            VerificationStage::Waiting
                | VerificationStage::Code(_)
                | VerificationStage::Scan
                | VerificationStage::CodeScanned
                | VerificationStage::Emoji(_)
                | VerificationStage::Confirmed
        )
    }
}

impl ChatView {
    pub fn verification_changed(&mut self, verification: Verification, cx: &mut Context<Self>) {
        match self.verification.as_mut() {
            Some(view)
                if view.verification.id == verification.id
                    && !matches!(verification.stage, VerificationStage::Incoming { .. }) =>
            {
                let scanning = matches!(
                    verification.stage,
                    VerificationStage::Code(_) | VerificationStage::Scan
                );
                view.verification.can_scan = verification.can_scan;
                view.scanned |= view.scan.is_some()
                    && matches!(verification.stage, VerificationStage::Confirmed);
                view.verification.stage = verification.stage;
                if !scanning && view.scan.is_some() {
                    self.stop_scan(cx);
                }
            }
            _ => {
                let person = self.person_to_verify(&verification.id.user_id, cx);
                self.verification = Some(VerificationView::new(verification, &person));
            }
        }
        cx.notify();
    }

    fn person_to_verify(&self, user_id: &Arc<str>, cx: &Context<Self>) -> String {
        let known = self
            .find_member(user_id)
            .map(|person| person.name.clone())
            .or_else(|| {
                let room = self
                    .rooms
                    .iter()
                    .find(|room| room.direct_user.as_ref() == Some(user_id))?;
                Some(room.name.clone().into())
            })
            .unwrap_or_else(|| user_id.clone().into());
        let name = people::name(user_id, known, cx);
        if *name == **user_id {
            name.to_string()
        } else {
            format!("{name} ({user_id})")
        }
    }

    pub fn verification_failed(&mut self, message: &str, cx: &mut Context<Self>) -> bool {
        if self
            .verification
            .as_ref()
            .is_some_and(|view| view.scan.is_some())
        {
            self.scan_problem(message.to_owned(), cx);
            return true;
        }
        match self.verification.as_mut() {
            Some(view) if view.is_running() => {
                view.verification.stage = VerificationStage::Cancelled(message.into());
                cx.notify();
                true
            }
            _ => false,
        }
    }

    pub(super) fn close_verification(&mut self) -> bool {
        let Some(view) = self
            .verification
            .take_if(|view| !matches!(view.verification.stage, VerificationStage::Incoming { .. }))
        else {
            return false;
        };
        self.client.security(SecurityCommand::StopCamera);
        if view.is_running() {
            self.client
                .security(SecurityCommand::Cancel(view.verification.id));
        }
        true
    }

    fn answer(
        &mut self,
        command: fn(VerificationId) -> SecurityCommand,
        stage: VerificationStage,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.verification.as_mut() {
            self.client.security(command(view.verification.id.clone()));
            view.verification.stage = stage;
            cx.notify();
        }
    }

    pub fn render_verification_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let view = self.verification.as_ref()?;
        if !matches!(view.verification.stage, VerificationStage::Incoming { .. }) {
            return None;
        }
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .px(px(BANNER_PADDING))
                .py(px(GAP))
                .bg(rgb(theme::SURFACE))
                .border_b_1()
                .border_color(rgb(theme::LINE))
                .child(
                    div()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(icons::SHIELD_LOCK),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(theme::TEXT))
                        .child(view.prompt.clone()),
                )
                .child(
                    button("decline-verification", "Decline", ButtonKind::Plain).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.answer(
                                SecurityCommand::Cancel,
                                VerificationStage::Cancelled("You declined the request.".into()),
                                cx,
                            );
                            this.verification = None;
                        }),
                    ),
                )
                .child(
                    button("accept-verification", "Verify", ButtonKind::Primary).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.answer(SecurityCommand::Accept, VerificationStage::Waiting, cx)
                        }),
                    ),
                )
                .into_any_element(),
        )
    }

    pub fn render_verification(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let view = self.verification.as_ref()?;
        let close = |label: &'static str, cx: &mut Context<Self>| {
            button("verification-close", label, ButtonKind::Plain).on_click(cx.listener(
                |this, _, _, cx| {
                    this.close_dialogs(cx);
                },
            ))
        };
        let actions = div().flex().justify_end().gap(px(GAP));
        let text = |text: SharedString, color: u32| {
            div()
                .w_full()
                .whitespace_normal()
                .text_color(rgb(color))
                .child(text)
        };
        let code = match &view.verification.stage {
            VerificationStage::Code(image) => Some(image),
            _ => None,
        };
        if let Some(scan) = &view.scan {
            return Some(dialog::render(
                view.title.clone(),
                scan::render(scan, cx),
                "Show the code on the other device, then scan it here.".into(),
                cx,
            ));
        }
        let scan = view.verification.can_scan.then(|| {
            button("scan-code", "Scan their code", ButtonKind::Plain)
                .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx)))
        });
        let (body, hint): (AnyElement, &'static str) = match &view.verification.stage {
            VerificationStage::Incoming { .. } => return None,
            VerificationStage::Code(_) | VerificationStage::Scan => (
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP * 2.0))
                    .when_some(code, |this, image| {
                        this.child(
                            div()
                                .flex()
                                .justify_center()
                                .child(crate::ui::qr_code(image)),
                        )
                    })
                    .child(actions.child(close("Cancel", cx)).children(scan).child(
                        button("use-emoji", "Compare emoji", ButtonKind::Plain).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.answer(
                                    SecurityCommand::UseEmoji,
                                    VerificationStage::Waiting,
                                    cx,
                                )
                            }),
                        ),
                    ))
                    .into_any_element(),
                match code {
                    Some(_) => "Scan this code with the other device.",
                    None => "Scan the code of the other device, or compare emoji.",
                },
            ),
            VerificationStage::CodeScanned => (
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP * 2.0))
                    .child(text(
                        "Does the other device say that the scan worked?".into(),
                        theme::TEXT_BRIGHT,
                    ))
                    .child(
                        actions
                            .child(button("scan-failed", "No", ButtonKind::Danger).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.answer(
                                        SecurityCommand::Mismatch,
                                        VerificationStage::Cancelled(
                                            "The scan didn't work, so nothing was verified.".into(),
                                        ),
                                        cx,
                                    )
                                }),
                            ))
                            .child(button("scan-worked", "Yes", ButtonKind::Primary).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.answer(
                                        SecurityCommand::Confirm,
                                        VerificationStage::Confirmed,
                                        cx,
                                    )
                                }),
                            )),
                    )
                    .into_any_element(),
                "Your code was scanned.",
            ),
            VerificationStage::Waiting => (
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP * 2.0))
                    .child(text(
                        if view.verification.own {
                            "Open your other device and accept the request there.".into()
                        } else {
                            "Waiting for them to accept the request.".into()
                        },
                        theme::TEXT,
                    ))
                    .child(actions.child(close("Cancel", cx)))
                    .into_any_element(),
                "",
            ),
            VerificationStage::Emoji(emoji) => (
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP * 2.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap(px(GAP))
                            .children(emoji.iter().map(|emoji| {
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .w(px(EMOJI_WIDTH))
                                    .child(div().text_size(px(EMOJI_SIZE)).child(emoji.symbol))
                                    .child(
                                        div()
                                            .text_size(px(theme::SMALL_TEXT_SIZE))
                                            .text_color(rgb(theme::TEXT_SECONDARY))
                                            .child(emoji.name),
                                    )
                            })),
                    )
                    .child(text("Do they match?".into(), theme::TEXT_BRIGHT))
                    .child(
                        actions
                            .child(
                                button("emoji-mismatch", "They don't match", ButtonKind::Danger)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.answer(
                                            SecurityCommand::Mismatch,
                                            VerificationStage::Cancelled(
                                                "The emoji didn't match, so nothing was verified."
                                                    .into(),
                                            ),
                                            cx,
                                        )
                                    })),
                            )
                            .child(
                                button("emoji-match", "They match", ButtonKind::Primary).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.answer(
                                            SecurityCommand::Confirm,
                                            VerificationStage::Confirmed,
                                            cx,
                                        )
                                    }),
                                ),
                            ),
                    )
                    .into_any_element(),
                "Check that the other side shows the same emoji in the same order.",
            ),
            VerificationStage::Confirmed => (
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP * 2.0))
                    .child(text(
                        if view.scanned {
                            "The scan worked. Confirm it on the other side.".into()
                        } else {
                            "Waiting for the other side to confirm.".into()
                        },
                        theme::TEXT,
                    ))
                    .child(actions.child(close("Cancel", cx)))
                    .into_any_element(),
                "",
            ),
            VerificationStage::Done => (
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP * 2.0))
                    .child(text(
                        if view.verification.own {
                            "Your devices are verified. Your encrypted messages unlock in a moment."
                                .into()
                        } else {
                            "They are verified.".into()
                        },
                        theme::TEXT,
                    ))
                    .child(actions.child(close("Done", cx)))
                    .into_any_element(),
                "",
            ),
            VerificationStage::Cancelled(reason) => (
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP * 2.0))
                    .child(text("Verification didn't finish.".into(), theme::ERROR))
                    .child(text(reason.clone().into(), theme::TEXT_SECONDARY))
                    .child(actions.child(close("Close", cx)))
                    .into_any_element(),
                "",
            ),
        };
        Some(dialog::render(view.title.clone(), body, hint.into(), cx))
    }
}
