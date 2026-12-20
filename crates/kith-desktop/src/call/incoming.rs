use crate::zoom::px;
use gpui::{AnyElement, App, Context, FontWeight, div, prelude::*, rgb};
use kith_core::IncomingCall;

use crate::{
    avatar::Avatar,
    people,
    profile::ProfileStore,
    root::Root,
    theme,
    ui::{ButtonKind, button},
};

use super::{CallView, ShowCall};

const WIDTH: f32 = 320.0;
const TOP: f32 = 56.0;
const PADDING: f32 = 16.0;
const GAP: f32 = 12.0;
const AVATAR_SIZE: f32 = 44.0;
const STRIP_AVATAR: f32 = 28.0;
const STRIP_GAP: f32 = 8.0;

pub fn caller(call: &IncomingCall, cx: &App) -> String {
    people::name(&call.user_id, &call.name, cx).to_string()
}

pub fn label(call: &IncomingCall) -> &'static str {
    if call.video {
        "Incoming video call"
    } else {
        "Incoming call"
    }
}

pub fn render(call: &IncomingCall, cx: &mut Context<Root>) -> AnyElement {
    div()
        .absolute()
        .top(px(TOP))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            div()
                .id("incoming-call")
                .occlude()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .w(px(WIDTH))
                .p(px(PADDING))
                .rounded(px(theme::PANEL_RADIUS))
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgb(theme::POPOVER_LINE))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .child(cx.global::<ProfileStore>().avatars().render(
                            &Avatar::new(&call.user_id, call.avatar.clone()),
                            AVATAR_SIZE,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::TEXT_BRIGHT))
                                        .child(caller(call, cx)),
                                )
                                .child(
                                    div()
                                        .text_color(rgb(theme::TEXT_SECONDARY))
                                        .text_size(px(theme::LABEL_TEXT_SIZE))
                                        .child(label(call)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(GAP))
                        .child(
                            button("decline-call", "Decline", ButtonKind::Danger)
                                .on_click(cx.listener(|root, _, _, _| root.decline_call())),
                        )
                        .child(
                            button("answer-call", "Answer", ButtonKind::Primary).on_click(
                                cx.listener(|root, _, window, cx| root.answer_call(window, cx)),
                            ),
                        ),
                ),
        )
        .into_any_element()
}

impl CallView {
    pub(super) fn render_incoming(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let call = self.incoming.as_ref()?;
        let room_id = call.room_id.clone();
        Some(
            super::panel::strip()
                .flex_wrap()
                .gap(px(STRIP_GAP))
                .child(self.avatars.render(
                    &Avatar::new(&call.user_id, call.avatar.clone()),
                    STRIP_AVATAR,
                ))
                .child(super::panel::strip_text(
                    caller(call, cx).into(),
                    label(call).into_any_element(),
                ))
                .child(
                    div()
                        .flex()
                        .w_full()
                        .gap(px(STRIP_GAP))
                        .child(
                            button("strip-decline", "Decline", ButtonKind::Danger)
                                .flex_1()
                                .on_click(cx.listener(|this, _, _, _| this.client.decline_call())),
                        )
                        .child(
                            button("strip-answer", "Answer", ButtonKind::Primary)
                                .flex_1()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.client.answer_call();
                                    cx.emit(ShowCall(room_id.clone()));
                                })),
                        ),
                )
                .into_any_element(),
        )
    }
}
