use std::ops::Range;

use crate::zoom::px;
use gpui::{
    AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, SharedString, div, prelude::*,
    rgb, uniform_list,
};

use crate::{
    emoji::{render_emoji, render_image},
    icons, theme,
    ui::{icon_button, tooltip},
};

use super::{CELL, EmojiPicker, PADDING, Row, SectionIcon};

const EMOJI_SIZE: f32 = 28.0;
const STICKER_SIZE: f32 = 64.0;
const HEADER_ICON: f32 = 16.0;
const PREVIEW_SIZE: f32 = 32.0;
const FOOTER_HEIGHT: f32 = 48.0;
const TAB_SIZE: f32 = 28.0;
const GAP: f32 = 6.0;

impl EmojiPicker {
    pub(super) fn render_grid(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let content = if self.rows.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::MUTED))
                .child(match (self.stickers, self.query.trim().is_empty()) {
                    (false, true) => "Loading",
                    (false, false) => "No emoji match.",
                    (true, true) => "No sticker packs yet. Add one in Manage emoji.",
                    (true, false) => "No stickers match.",
                })
                .into_any_element()
        } else if self.stickers {
            self.render_sticker_list(cx)
        } else {
            uniform_list(
                "emoji-grid",
                self.rows.len(),
                cx.processor(|this, range: Range<usize>, _, cx| this.render_rows(range, cx)),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .px(px(PADDING))
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .when(self.query.trim().is_empty(), |this| {
                this.child(self.render_tabs(cx))
            })
            .child(content)
            .child(self.render_preview(cx))
            .into_any_element()
    }

    fn render_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        range
            .filter_map(|index| Some((index, *self.rows.get(index)?)))
            .map(|(index, row)| match row {
                Row::Header(section) => self.render_header_row(section, cx),
                Row::Cells { section, start } => self.render_cells(index, section, start, cx),
            })
            .collect()
    }

    pub(super) fn render_header_row(&self, section: usize, cx: &mut Context<Self>) -> AnyElement {
        let section = &self.sections[section];
        let icon = match &section.icon {
            SectionIcon::Icon(icon) => div().child(*icon).into_any_element(),
            SectionIcon::Pack(Some(avatar)) => render_image(avatar, HEADER_ICON, cx),
            SectionIcon::Pack(None) => div().child(icons::PACKAGE).into_any_element(),
        };
        div()
            .h(px(CELL))
            .flex()
            .items_center()
            .gap(px(GAP))
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::MUTED))
            .child(icon)
            .child(div().min_w_0().truncate().child(section.label.clone()))
            .into_any_element()
    }

    pub(super) fn render_cells(
        &self,
        row: usize,
        section: usize,
        start: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let emoji = &self.sections[section].emoji;
        let (columns, cell) = (self.columns(), self.cell_size());
        let size = if self.stickers {
            STICKER_SIZE
        } else {
            EMOJI_SIZE
        };
        let end = (start + columns).min(emoji.len());
        div()
            .h(px(cell))
            .flex()
            .children(emoji[start..end].iter().enumerate().map(|(offset, emoji)| {
                let (hovered, clicked, pointed) = (emoji.clone(), emoji.clone(), emoji.clone());
                div()
                    .id(("emoji-cell", row * columns + offset))
                    .size(px(cell))
                    .rounded(px(theme::RADIUS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::FIELD)))
                    .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                        if *inside && this.hovered.as_ref() != Some(&hovered) {
                            this.hovered = Some(hovered.clone());
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.pick(clicked.clone(), event.modifiers().shift, window, cx)
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let source = this.source(&pointed, cx);
                            let favorite = !this.stickers;
                            crate::emoji::open_menu(source, favorite, event.position, window, cx)
                        }),
                    )
                    .child(render_emoji(emoji, size, cx))
            }))
            .into_any_element()
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .px(px(PADDING))
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .text_color(rgb(theme::TEXT_SECONDARY))
            .children(self.sections.iter().enumerate().map(|(index, section)| {
                let icon = match &section.icon {
                    SectionIcon::Icon(icon) => div().child(*icon).into_any_element(),
                    SectionIcon::Pack(Some(avatar)) => render_image(avatar, HEADER_ICON, cx),
                    SectionIcon::Pack(None) => div().child(icons::PACKAGE).into_any_element(),
                };
                let row = self.section_rows[index];
                div()
                    .id(("emoji-tab", index))
                    .size(px(TAB_SIZE))
                    .rounded(px(theme::RADIUS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(rgb(theme::FIELD))
                            .text_color(rgb(theme::TEXT_BRIGHT))
                    })
                    .tooltip(tooltip(section.label.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.scroll_to_row(row);
                        cx.notify();
                    }))
                    .child(icon)
            }))
            .into_any_element()
    }

    fn render_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let footer = div()
            .flex_none()
            .h(px(FOOTER_HEIGHT))
            .flex()
            .items_center()
            .gap(px(PADDING))
            .px(px(PADDING))
            .border_t_1()
            .border_color(rgb(theme::LINE));
        let Some(emoji) = &self.hovered else {
            return footer
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .child(if self.stickers {
                            "Shift-click to send several. Right-click for more."
                        } else {
                            "Shift-click to pick several. Right-click for more."
                        }),
                )
                .into_any_element();
        };
        if self.stickers {
            let label = cx
                .global::<super::EmojiStore>()
                .sticker(&emoji.key)
                .map(|sticker| SharedString::from(sticker.body.clone()))
                .unwrap_or_default();
            return footer
                .child(render_emoji(emoji, PREVIEW_SIZE, cx))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .into_any_element();
        }
        let store = cx.global::<super::EmojiStore>();
        let favorite = store.settings().is_favorite(emoji);
        let addable = emoji.media.is_some();
        let label: SharedString = emoji
            .shortcode
            .as_ref()
            .map_or_else(|| emoji.key.to_string(), |code| format!(":{code}:"))
            .into();
        footer
            .child(render_emoji(emoji, PREVIEW_SIZE, cx))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child({
                let emoji = emoji.clone();
                icon_button(
                    "emoji-favorite",
                    if favorite {
                        icons::STAR
                    } else {
                        icons::STAR_OUTLINE
                    },
                    if favorite {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    },
                )
                .h(px(PREVIEW_SIZE))
                .when(favorite, |this| this.text_color(rgb(theme::TEXT_BRIGHT)))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.toggle_favorite(emoji.clone(), cx)),
                )
            })
            .when(addable, |this| {
                let emoji = emoji.clone();
                this.child(
                    icon_button("emoji-add-mine", icons::IMAGE_PLUS, "Copy to pack")
                        .h(px(PREVIEW_SIZE))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.copy_to_pack(emoji.clone(), window, cx)
                        })),
                )
            })
            .into_any_element()
    }
}
