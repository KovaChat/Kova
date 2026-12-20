use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, Stateful, div, prelude::*, relative, rgb,
};

use crate::{
    icons,
    profile::ProfileStore,
    settings, theme,
    ui::{icon_button, tooltip},
};

use super::{ChatView, popover::AudioSide};

const HEIGHT: f32 = 52.0;
const AVATAR_SIZE: f32 = 28.0;
const GAP: f32 = 8.0;
const PADDING: f32 = 14.0;
const STATUS_SIZE: f32 = 11.0;
const BUTTON_HEIGHT: f32 = 26.0;
const BUTTON_PADDING: f32 = 3.0;
const ARROW_SIZE: f32 = 12.0;

impl ChatView {
    pub fn render_user_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let status = cx
            .global::<ProfileStore>()
            .own_status()
            .map_or_else(|| self.user_id.clone(), |line| line.label.clone());
        let call = self.call.read(cx);
        let (muted, deafened) = (call.is_muted(), call.is_deafened());
        let (microphone, microphone_label) = if muted {
            (icons::MICROPHONE_OFF, "Unmute (Ctrl+Shift+M)")
        } else {
            (icons::MICROPHONE, "Mute (Ctrl+Shift+M)")
        };
        let (headphones, headphones_label) = if deafened {
            (icons::HEADPHONES_OFF, "Undeafen (Ctrl+Shift+D)")
        } else {
            (icons::HEADPHONES, "Deafen (Ctrl+Shift+D)")
        };
        let off = |this: Stateful<Div>| this.text_color(rgb(theme::ERROR));
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEIGHT))
            .pl(px(PADDING))
            .pr(px(GAP))
            .bg(rgb(theme::FIELD))
            .child(
                div()
                    .id("profile-button")
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(GAP))
                    .min_w_0()
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.toggle_profile_popover(window, cx)
                        }),
                    )
                    .child(self.avatars.render(&self.profile, AVATAR_SIZE))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_height(relative(1.2))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::LABEL_TEXT_SIZE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_BRIGHT))
                                    .child(self.display_name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(STATUS_SIZE))
                                    .text_color(rgb(theme::MUTED))
                                    .child(status),
                            ),
                    ),
            )
            .child(with_arrow(
                icon_button("panel-mute", microphone, microphone_label)
                    .when(muted, off)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.call.update(cx, |call, cx| call.toggle_mute(cx))
                    })),
                ("input-menu", "Microphone options", AudioSide::Input),
                self.audio_popover(),
                cx,
            ))
            .child(with_arrow(
                icon_button("panel-deafen", headphones, headphones_label)
                    .when(deafened, off)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.call.update(cx, |call, cx| call.toggle_deafen(cx))
                    })),
                ("output-menu", "Headphones options", AudioSide::Output),
                self.audio_popover(),
                cx,
            ))
            .child(
                icon_button("panel-settings", icons::SETTINGS, "Settings (Ctrl+,)").on_click(
                    |_, window, cx| window.dispatch_action(Box::new(settings::OpenSettings), cx),
                ),
            )
            .into_any_element()
    }
}

fn with_arrow(
    button: Stateful<Div>,
    (id, label, side): (&'static str, &'static str, AudioSide),
    shown: Option<AudioSide>,
    cx: &mut Context<ChatView>,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(theme::RADIUS))
        .when(shown == Some(side), |this| this.bg(rgb(theme::SELECTED)))
        .child(button.min_w_0().h(px(BUTTON_HEIGHT)).px(px(BUTTON_PADDING)))
        .child(
            div()
                .id(id)
                .flex()
                .items_center()
                .h(px(BUTTON_HEIGHT))
                .pr(px(BUTTON_PADDING))
                .text_color(rgb(theme::MUTED))
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                .tooltip(tooltip(label))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_audio_popover(side, cx)
                    }),
                )
                .child(icons::CHEVRON_UP.size(ARROW_SIZE)),
        )
}
