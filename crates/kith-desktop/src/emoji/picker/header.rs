use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, rgb};
use kith_core::{EmojiCommand, SKIN_TONES, tone_sample};

use crate::{
    emoji::{EmojiStore, render_emoji},
    icons, theme,
    ui::{icon_button, tooltip},
};

use super::{EmojiPicker, PADDING, SEARCH_CONTEXT};

const TONE_SIZE: f32 = 22.0;
const TONE_BUTTON: f32 = 30.0;

impl EmojiPicker {
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let tone = cx.global::<EmojiStore>().settings().skin_tone;
        let title = div()
            .key_context(SEARCH_CONTEXT)
            .flex_1()
            .min_w_0()
            .child(self.search.clone());
        div()
            .flex()
            .flex_col()
            .children(self.render_modes(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(PADDING / 2.0))
                    .p(px(PADDING))
                    .child(title)
                    .when(!self.stickers, |this| {
                        this.child(
                            div()
                                .id("emoji-tone")
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(TONE_BUTTON))
                                .rounded(px(theme::RADIUS))
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(theme::FIELD)))
                                .tooltip(tooltip("Skin tone"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.choosing_tone = !this.choosing_tone;
                                    cx.notify();
                                }))
                                .child(render_emoji(&tone_sample(tone), TONE_SIZE, cx)),
                        )
                    })
                    .child(
                        icon_button("emoji-packs", icons::PACKAGE, "Manage emoji")
                            .h(px(TONE_BUTTON))
                            .on_click(cx.listener(|this, _, window, cx| this.manage(window, cx))),
                    ),
            )
            .when(self.choosing_tone, |this| {
                this.child(
                    div()
                        .flex()
                        .justify_end()
                        .px(px(PADDING))
                        .pb(px(PADDING))
                        .children((0..SKIN_TONES).map(|option| {
                            div()
                                .id(("emoji-tone-option", usize::from(option)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(TONE_BUTTON))
                                .rounded(px(theme::RADIUS))
                                .cursor_pointer()
                                .when(option == tone, |this| this.bg(rgb(theme::SELECTED)))
                                .hover(|style| style.bg(rgb(theme::FIELD)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.choosing_tone = false;
                                    cx.global::<EmojiStore>()
                                        .command(EmojiCommand::SetSkinTone(option));
                                    cx.notify();
                                }))
                                .child(render_emoji(&tone_sample(option), TONE_SIZE, cx))
                        })),
                )
            })
            .into_any_element()
    }
}
