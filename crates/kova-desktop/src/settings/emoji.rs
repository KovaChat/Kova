use crate::zoom::px;
use gpui::{AnyElement, App, Context, div, prelude::*, rgb};
use kova_core::{Emoji, EmojiCommand, MAX_QUICK_REACTIONS};

use crate::{
    emoji::{EmojiStore, render_emoji},
    icons, theme,
};

use super::{
    controls::{Page, button, group, note, page},
    view::SettingsView,
};

const GAP: f32 = 8.0;
const EMOJI_SIZE: f32 = 20.0;

impl SettingsView {
    fn quick_reactions(cx: &App) -> Vec<Emoji> {
        cx.global::<EmojiStore>().settings().quick_reactions.clone()
    }

    pub(super) fn add_quick_reaction(&mut self, emoji: Emoji, cx: &mut Context<Self>) {
        let mut reactions = Self::quick_reactions(cx);
        if reactions.contains(&emoji) {
            return;
        }
        if reactions.len() >= MAX_QUICK_REACTIONS {
            self.status =
                Some(format!("You can have up to {MAX_QUICK_REACTIONS} quick reactions.").into());
            cx.notify();
            return;
        }
        reactions.push(emoji);
        cx.global::<EmojiStore>()
            .command(EmojiCommand::SetQuickReactions(reactions));
        cx.notify();
    }

    fn remove_quick_reaction(&mut self, index: usize, cx: &mut Context<Self>) {
        let mut reactions = Self::quick_reactions(cx);
        if index < reactions.len() {
            reactions.remove(index);
            cx.global::<EmojiStore>()
                .command(EmojiCommand::SetQuickReactions(reactions));
        }
        cx.notify();
    }

    pub(super) fn render_emoji_section(&self, cx: &mut Context<Self>) -> Page {
        let reactions = Self::quick_reactions(cx);
        let full = reactions.len() >= MAX_QUICK_REACTIONS;
        let chips: Vec<AnyElement> = reactions
            .iter()
            .enumerate()
            .map(|(index, emoji)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP / 2.0))
                    .px(px(GAP))
                    .py(px(GAP / 2.0))
                    .rounded(px(theme::RADIUS))
                    .bg(rgb(theme::FIELD))
                    .child(render_emoji(emoji, EMOJI_SIZE, cx))
                    .child(
                        div()
                            .id(("remove-reaction", index))
                            .text_color(rgb(theme::MUTED))
                            .cursor_pointer()
                            .hover(|style| style.text_color(rgb(theme::ERROR)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.remove_quick_reaction(index, cx)
                            }))
                            .child(icons::CLOSE),
                    )
                    .into_any_element()
            })
            .collect();
        let count = reactions.len();
        let page = page(
            "Emoji",
            "Your emoji packs, quick reactions and favorites, synced to your account so every device shows the same ones.",
            vec![
                (group(
                    "Emoji packs",
                    vec![self.emoji_manager.clone().into_any_element()],
                )),
                (group(
                    "Quick reactions",
                    vec![
                        note(format!(
                            "Shown first when you right-click a message. {count} of {MAX_QUICK_REACTIONS} used."
                        )),
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(GAP))
                            .py(px(GAP))
                            .children(chips)
                            .when(reactions.is_empty(), |this| {
                                this.child(
                                    div()
                                        .text_color(rgb(theme::DIM))
                                        .child("No quick reactions yet."),
                                )
                            })
                            .when(!full, |this| {
                                this.child(button(
                                    "add-reaction",
                                    "Add",
                                    false,
                                    Box::new(|this, event, window, cx| {
                                        let position = event.position();
                                        this.picker.update(cx, |picker, cx| {
                                            picker.open(position, false, window, cx)
                                        });
                                    }),
                                    cx,
                                ))
                            })
                            .into_any_element(),
                    ],
                )),
                (group(
                    "Favorites",
                    vec![note(
                        "Right-click an emoji in the picker, or use the star in its preview, to add it to Favorites. Favorites come first in the picker and in :shortcode: suggestions.",
                    )],
                )),
            ],
        );
        Page { wide: true, ..page }
    }
}
