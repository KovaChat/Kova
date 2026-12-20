use std::{ops::Range, sync::Arc};

use crate::zoom::{px, unzoom};
use gpui::{
    AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, canvas, div, prelude::*,
    relative, rgb, uniform_list,
};
use kova_core::{EmojiCommand, ManagedPack, PackEdit, PackRef};

use crate::{
    emoji::{CopySource, render_emoji},
    icons, theme,
    ui::{self, ButtonKind, check_box, icon_button},
};

use super::{Confirm, EmojiManager, GAP, PADDING, button, menu::Menu};

const CELL_WIDTH: f32 = 96.0;
const CELL_HEIGHT: f32 = 84.0;
const CELL_EMOJI: f32 = 40.0;
const CELL_GROUP: &str = "emoji-entry";
const BAR_HEIGHT: f32 = 48.0;
const EMPTY_WIDTH: f32 = 360.0;

impl EmojiManager {
    pub(super) fn render_toolbar(&self, pack: &ManagedPack, cx: &mut Context<Self>) -> AnyElement {
        let bar = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(GAP))
            .h(px(BAR_HEIGHT))
            .px(px(PADDING));
        if self.checked.is_empty() {
            return bar
                .child(div().flex_1().min_w_0().child(self.search.clone()))
                .into_any_element();
        }
        let count = self.checked.len();
        if self.confirm == Some(Confirm::Selected) {
            return bar
                .child(
                    div()
                        .flex_1()
                        .child(format!("Delete {count} emoji for everyone?")),
                )
                .child(button(
                    "emoji-delete-keep",
                    "Cancel",
                    ButtonKind::Quiet,
                    true,
                    cx,
                    |this, _, cx| {
                        this.confirm = None;
                        cx.notify();
                    },
                ))
                .child(button(
                    "emoji-delete-selected",
                    "Delete",
                    ButtonKind::Danger,
                    true,
                    cx,
                    |this, _, cx| {
                        let codes: Vec<Arc<str>> = this.checked.drain().collect();
                        this.edit(vec![PackEdit::Remove(codes)], cx)
                    },
                ))
                .into_any_element();
        }
        let has_targets = !self.targets().is_empty();
        let menu = |id: &'static str, label: &'static str, menu: Menu| {
            ui::button(id, label, ButtonKind::Plain).on_click(cx.listener(
                move |this, event: &ClickEvent, _, cx| this.open_menu(menu, event.position(), cx),
            ))
        };
        let (copy, shift) = (
            menu("emoji-copy", "Copy to", Menu::Copy),
            menu("emoji-move", "Move to", Menu::Move),
        );
        bar.child(
            icon_button("emoji-clear-selection", icons::CLOSE, "Clear the selection").on_click(
                cx.listener(|this, _, _, cx| {
                    this.checked.clear();
                    cx.notify();
                }),
            ),
        )
        .child(div().flex_1().child(format!("{count} selected")))
        .when(count < self.filtered.len(), |this| {
            this.child(button(
                "emoji-select-all",
                "Select all",
                ButtonKind::Quiet,
                true,
                cx,
                |this, _, cx| this.select_all(cx),
            ))
        })
        .when(has_targets, |this| this.child(copy))
        .when(has_targets && pack.editable, |this| this.child(shift))
        .when(pack.editable, |this| {
            this.child(button(
                "emoji-delete-selected",
                "Delete",
                ButtonKind::Danger,
                true,
                cx,
                |this, _, cx| {
                    this.confirm = Some(Confirm::Selected);
                    cx.notify();
                },
            ))
        })
        .into_any_element()
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        let codes: Vec<Arc<str>> = self
            .current()
            .map(|pack| {
                self.filtered
                    .iter()
                    .map(|index| pack.entries[*index].shortcode.clone())
                    .collect()
            })
            .unwrap_or_default();
        self.checked.extend(codes);
        cx.notify();
    }

    fn toggle(&mut self, code: &Arc<str>, cx: &mut Context<Self>) {
        if !self.checked.remove(code) {
            self.checked.insert(code.clone());
        }
        self.focused = None;
        self.confirm = None;
        cx.notify();
    }

    pub(super) fn render_grid(&self, pack: &ManagedPack, cx: &mut Context<Self>) -> AnyElement {
        if self.filtered.is_empty() && self.query.is_empty() && pack.editable {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(GAP))
                        .w(px(EMPTY_WIDTH))
                        .max_w_full()
                        .child(ui::empty::big_icon(icons::EMOJI))
                        .child(ui::empty::title("Add your first emoji"))
                        .child(ui::empty::text(
                            "Drop pictures here, or press Add images. Each one becomes an emoji you can use in every room.",
                        )),
                )
                .into_any_element();
        }
        if self.filtered.is_empty() {
            let text = if self.query.is_empty() {
                "This pack is empty."
            } else {
                "No emoji match."
            };
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::MUTED))
                .child(text)
                .into_any_element();
        }
        let entity = cx.entity().downgrade();
        let known = self.grid_width;
        let probe = canvas(
            move |bounds, _, cx| {
                let width = unzoom(bounds.size.width);
                if width != known {
                    cx.defer(move |cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.grid_width = width;
                            cx.notify();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let columns = self.columns();
        div()
            .relative()
            .flex_1()
            .flex()
            .flex_col()
            .child(probe)
            .child(
                uniform_list(
                    "emoji-manager-grid",
                    self.filtered.len().div_ceil(columns),
                    cx.processor(|this, range: Range<usize>, _, cx| this.render_rows(range, cx)),
                )
                .track_scroll(&self.scroll)
                .flex_1()
                .px(px(GAP)),
            )
            .into_any_element()
    }

    fn columns(&self) -> usize {
        ((self.grid_width - 2.0 * GAP) / CELL_WIDTH).max(1.0) as usize
    }

    fn render_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pack) = self.current().cloned() else {
            return Vec::new();
        };
        range
            .map(|row| {
                let columns = self.columns();
                let start = row * columns;
                let end = (start + columns).min(self.filtered.len());
                div()
                    .w_full()
                    .h(px(CELL_HEIGHT))
                    .flex()
                    .children(
                        self.filtered[start..end]
                            .iter()
                            .map(|index| self.render_cell(&pack, *index, cx)),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn render_cell(&self, pack: &ManagedPack, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let entry = &pack.entries[index];
        let checked = self.checked.contains(&entry.shortcode);
        let focused = self.focused.as_ref() == Some(&entry.shortcode);
        let pointed = CopySource {
            emoji: entry.emoji.clone(),
            image: entry.image.clone(),
        };
        let (clicked, ticked) = (entry.shortcode.clone(), entry.shortcode.clone());
        let picking = !self.checked.is_empty();
        div()
            .id(("emoji-entry", index))
            .group(CELL_GROUP)
            .relative()
            .w(relative(1.0 / self.columns() as f32))
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(GAP / 2.0))
            .px(px(GAP / 2.0))
            .rounded(px(theme::RADIUS))
            .when(focused || checked, |this| this.bg(rgb(theme::SELECTED)))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::FIELD)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let keys = event.modifiers();
                if picking || keys.secondary(cx) || keys.shift {
                    this.toggle(&clicked, cx);
                } else {
                    this.focus_emoji(clicked.clone(), window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, window, cx| {
                    crate::emoji::open_menu(pointed.clone(), false, event.position, window, cx)
                }),
            )
            .child(
                div()
                    .id(("emoji-check", index))
                    .absolute()
                    .top(px(GAP / 2.0))
                    .left(px(GAP / 2.0))
                    .when(!picking, |this| {
                        this.invisible()
                            .group_hover(CELL_GROUP, |style| style.visible())
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle(&ticked, cx);
                    }))
                    .child(check_box(checked)),
            )
            .child(render_emoji(&entry.emoji, CELL_EMOJI, cx))
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .children(self.labels.get(index).cloned()),
            )
            .into_any_element()
    }

    pub(super) fn transfer(&mut self, to: PackRef, keep: bool, cx: &mut Context<Self>) {
        let Some(from) = self.pack.clone() else {
            return;
        };
        let shortcodes: Vec<Arc<str>> = self.checked.drain().collect();
        if shortcodes.is_empty() {
            return;
        }
        self.send(
            EmojiCommand::CopyEmoji {
                from,
                to,
                shortcodes,
                keep,
            },
            cx,
        );
    }
}
