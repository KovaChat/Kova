use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, App, Context, ScrollStrategy, div, list, prelude::*};
use kith_core::{Emoji, Sticker};

use crate::{emoji::EmojiStore, ui::choice};

use super::{EmojiPicker, PADDING, Section, SectionIcon};

const MODE_GAP: f32 = 4.0;

impl EmojiPicker {
    pub(super) fn sticker_sections(&mut self, cx: &App) {
        let query = self.query.trim().to_lowercase();
        for pack in cx.global::<EmojiStore>().stickers() {
            let emoji: Arc<[Emoji]> = pack
                .stickers
                .iter()
                .filter(|sticker| matches(sticker, &query))
                .map(|sticker| sticker.emoji.clone())
                .collect();
            if !emoji.is_empty() {
                self.sections.push(Section {
                    icon: SectionIcon::Pack(pack.avatar.clone()),
                    label: pack
                        .name
                        .clone()
                        .map_or_else(|| "Your stickers".into(), Into::into),
                    emoji,
                });
            }
        }
    }

    pub(super) fn render_sticker_list(&self, cx: &mut Context<Self>) -> AnyElement {
        list(
            self.sticker_list.clone(),
            cx.processor(|this, index, _, cx| match this.rows.get(index).copied() {
                Some(super::Row::Header(section)) => this.render_header_row(section, cx),
                Some(super::Row::Cells { section, start }) => {
                    this.render_cells(index, section, start, cx)
                }
                None => div().into_any_element(),
            }),
        )
        .flex_1()
        .px(px(PADDING))
        .into_any_element()
    }

    pub(super) fn render_modes(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.allow_stickers {
            return None;
        }
        let tab = |id: &'static str, label: &'static str, stickers: bool| {
            choice(id, label, self.stickers == stickers)
                .flex_1()
                .on_click(cx.listener(move |this, _, _, cx| this.show_stickers(stickers, cx)))
        };
        Some(
            div()
                .flex()
                .gap(px(MODE_GAP))
                .px(px(PADDING))
                .pt(px(PADDING))
                .child(tab("picker-emoji", "Emoji", false))
                .child(tab("picker-stickers", "Stickers", true))
                .into_any_element(),
        )
    }

    fn show_stickers(&mut self, stickers: bool, cx: &mut Context<Self>) {
        if self.stickers != stickers {
            self.stickers = stickers;
            self.choosing_tone = false;
            self.search.update(cx, |search, cx| {
                search.set_placeholder(
                    if stickers {
                        "Search stickers"
                    } else {
                        "Search emoji"
                    },
                    cx,
                )
            });
            self.hovered = None;
            self.built = None;
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        }
    }
}

fn matches(sticker: &Sticker, query: &str) -> bool {
    query.is_empty()
        || sticker.body.to_lowercase().contains(query)
        || sticker
            .emoji
            .shortcode
            .as_deref()
            .is_some_and(|code| code.to_lowercase().contains(query))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stickers_match_their_shortcode_or_body() {
        let sticker = Sticker {
            emoji: Emoji::from_key("mxc://localhost/cat", Some("happy_cat")),
            body: "Cat waving".into(),
            width: None,
            height: None,
            mimetype: None,
        };
        assert!(matches(&sticker, ""));
        assert!(matches(&sticker, "happy"));
        assert!(matches(&sticker, "waving"));
        assert!(!matches(&sticker, "dog"));
    }
}
