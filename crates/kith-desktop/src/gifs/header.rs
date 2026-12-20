use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, ClickEvent, Context, Div, SharedString, Window, div, prelude::*, rgb};
use kith_core::{Gif, GifCommand};
use rustc_hash::FxHashMap;

use crate::{
    icons, theme,
    ui::{ButtonKind, button, choice, icon_button},
};

use super::{GifBrowser, SEARCH_CONTEXT, View};

const ROW_GAP: f32 = 8.0;
const ROW_PADDING: f32 = 12.0;
const DISABLED_OPACITY: f32 = 0.4;
pub(super) fn attribution() -> Div {
    div()
        .flex_none()
        .px(px(ROW_PADDING))
        .py(px(ROW_GAP / 2.0))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child("Powered by KLIPY")
}

impl GifBrowser {
    pub(super) fn render_header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let controls: Vec<AnyElement> = match &self.selection {
            Some(selection) => self.bulk_controls(selection, cx),
            None => self.controls(cx),
        };
        div()
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .p(px(ROW_PADDING))
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .key_context(SEARCH_CONTEXT)
                    .flex_1()
                    .min_w_0()
                    .child(self.search.clone()),
            )
            .children(controls)
            .child(
                icon_button("gif-close", icons::CLOSE, "Close (Esc)").on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)),
                ),
            )
            .into_any_element()
    }

    pub(super) fn render_chips(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.view != View::Klipy {
            return None;
        }
        let chips: Vec<(Arc<str>, Arc<str>)> = if self.query.trim().is_empty() {
            self.klipy
                .categories
                .iter()
                .map(|category| (category.name.clone(), category.query.clone()))
                .collect()
        } else {
            self.klipy
                .suggestions
                .iter()
                .map(|suggestion| (suggestion.clone(), suggestion.clone()))
                .collect()
        };
        if chips.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap(px(ROW_GAP / 2.0))
                .px(px(ROW_PADDING))
                .pt(px(ROW_PADDING))
                .children(
                    chips
                        .into_iter()
                        .enumerate()
                        .map(|(index, (label, query))| {
                            choice(("gif-chip", index), label, false).on_click(cx.listener(
                                move |this, _: &ClickEvent, window, cx| {
                                    this.search.update(cx, |search, cx| {
                                        search.set_text(&query, window, cx)
                                    });
                                },
                            ))
                        }),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_status(&self) -> Option<AnyElement> {
        let status = self.status.clone()?;
        Some(
            div()
                .px(px(ROW_PADDING))
                .pt(px(ROW_PADDING))
                .text_size(px(theme::LABEL_TEXT_SIZE))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(status)
                .into_any_element(),
        )
    }

    fn controls(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut controls = vec![
            button("gif-random", "Random", ButtonKind::Plain)
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.send_random(window, cx)),
                )
                .into_any_element(),
        ];
        if self.view == View::Recent && !self.library.recent.is_empty() {
            let clear = if self.armed_clear {
                button(
                    "gif-clear-recent",
                    "Click again to clear",
                    ButtonKind::Danger,
                )
            } else {
                button("gif-clear-recent", "Clear recent", ButtonKind::Plain)
            };
            controls.push(
                clear
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if this.armed_clear {
                            this.client.gifs(GifCommand::ClearRecent);
                        }
                        this.armed_clear = !this.armed_clear;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        controls.push(
            button("gif-select", "Select", ButtonKind::Plain)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.selection = Some(FxHashMap::default());
                    this.focus_search(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
        );
        controls
    }

    fn bulk_controls(
        &self,
        selection: &FxHashMap<Arc<str>, Gif>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let count = selection.len();
        let label = div()
            .text_color(rgb(theme::MUTED))
            .child(SharedString::from(format!("{count} selected")))
            .into_any_element();
        let when_any =
            |id: &'static str,
             text: &'static str,
             cx: &mut Context<Self>,
             action: fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>)| {
                if count == 0 {
                    button(id, text, ButtonKind::Plain)
                        .opacity(DISABLED_OPACITY)
                        .cursor_default()
                        .into_any_element()
                } else {
                    button(id, text, ButtonKind::Plain)
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            action(this, event, window, cx)
                        }))
                        .into_any_element()
                }
            };
        vec![
            label,
            when_any("gif-bulk-tag", "Tags", cx, |this, event, window, cx| {
                let gifs = this.selected_gifs();
                this.open_tagging(gifs, event.position(), window, cx);
            }),
            when_any("gif-bulk-favorite", "Favorite", cx, |this, _, _, _| {
                let gifs = this.selected_gifs();
                this.client.gifs(GifCommand::SetFavorite {
                    gifs,
                    favorite: true,
                });
            }),
            button("gif-bulk-all", "Select all", ButtonKind::Plain)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(selection) = &mut this.selection {
                        for gif in &this.items {
                            selection.insert(gif.url.clone(), gif.clone());
                        }
                    }
                    cx.notify();
                }))
                .into_any_element(),
            when_any("gif-bulk-clear", "Clear", cx, |this, _, _, cx| {
                if let Some(selection) = &mut this.selection {
                    selection.clear();
                }
                cx.notify();
            }),
            button("gif-bulk-done", "Done", ButtonKind::Primary)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.selection = None;
                    this.focus_search(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
        ]
    }

    fn selected_gifs(&self) -> Vec<Gif> {
        self.selection
            .as_ref()
            .map(|selection| selection.values().cloned().collect())
            .unwrap_or_default()
    }
}
