use std::{ops::Range, path::PathBuf};

use crate::zoom::px;
use gpui::{AnyElement, Context, Focusable, ObjectFit, Window, div, prelude::*, rgb, uniform_list};
use kith_core::{EditReport, PackEdit};

use crate::{
    emoji::EmojiStore,
    files::{self, Pick},
    theme,
    ui::{ButtonKind, picture},
};

use super::plan::{Plan, collect, item_problem};
use super::{EmojiManager, GAP, PADDING, View, button, typed_shortcode};

const ROW_HEIGHT: f32 = 36.0;
const PREVIEW: f32 = 24.0;
const NAME_WIDTH: f32 = 150.0;
const SIZE_WIDTH: f32 = 56.0;
pub(super) const KILOBYTE: u64 = 1024;
pub(super) const MEGABYTE: u64 = KILOBYTE * KILOBYTE;
const FAILURE_LIST_HEIGHT: f32 = 120.0;

impl EmojiManager {
    pub(super) fn choose_files(&mut self, directories: bool, cx: &mut Context<Self>) {
        let what = if directories {
            Pick::Folders
        } else {
            Pick::Files
        };
        files::pick(what, "Add", cx, Self::collect_files);
    }

    pub(super) fn collect_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let files = cx
                .background_executor()
                .spawn(async move { collect(paths) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if files.is_empty() {
                    this.status = Some(("No PNG, GIF, WebP or JPEG images there.".into(), true));
                } else {
                    let existing = this
                        .current()
                        .map(|pack| {
                            pack.entries
                                .iter()
                                .map(|entry| entry.shortcode.clone())
                                .collect()
                        })
                        .unwrap_or_default();
                    this.status = None;
                    this.view = View::Bulk(Plan::new(files, existing));
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_bulk(&self, plan: &Plan, cx: &mut Context<Self>) -> AnyElement {
        let ready = plan
            .items
            .iter()
            .filter(|item| item.problem.is_none())
            .count();
        let skipped = plan.items.len() - ready;
        let pack = self
            .current()
            .map(super::packs::pack_name)
            .unwrap_or_default();
        let footer = match (&plan.report, plan.uploading) {
            (Some(report), _) => self.render_bulk_report(report, cx),
            (None, true) => {
                let (done, total) = cx.global::<EmojiStore>().progress().unwrap_or((0, ready));
                div()
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(if done < total {
                        format!("Uploading {} of {total}", done + 1)
                    } else {
                        "Saving the pack".to_string()
                    })
                    .into_any_element()
            }
            (None, false) => div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(button(
                    "emoji-upload",
                    format!("Upload {ready}"),
                    ButtonKind::Primary,
                    ready > 0,
                    cx,
                    |this, _, cx| this.upload(cx),
                ))
                .child(button(
                    "emoji-upload-cancel",
                    "Cancel",
                    ButtonKind::Plain,
                    true,
                    cx,
                    |this, _, cx| {
                        this.view = View::Grid;
                        cx.notify();
                    },
                ))
                .when(skipped > 0, |this| {
                    this.child(
                        div()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(format!("{skipped} with a problem will be skipped.")),
                    )
                })
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .p(px(PADDING))
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(theme::TEXT_BRIGHT))
                            .child(format!("Add {} images to {pack}", plan.items.len())),
                    )
                    .child(
                        div()
                            .whitespace_normal()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child("Click a row to change its shortcode before uploading."),
                    ),
            )
            .child(
                uniform_list(
                    "emoji-plan",
                    plan.items.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        this.render_plan_rows(range, cx)
                    }),
                )
                .track_scroll(&plan.scroll)
                .flex_1(),
            )
            .children(self.render_plan_editor(plan, cx))
            .child(div().flex_none().p(px(PADDING)).child(footer))
            .into_any_element()
    }

    fn render_plan_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let View::Bulk(plan) = &self.view else {
            return Vec::new();
        };
        let locked = plan.uploading || plan.report.is_some();
        range
            .filter_map(|index| Some((index, plan.items.get(index)?)))
            .map(|(index, item)| {
                let focused = plan.focused == Some(index);
                let preview = match cx.global::<EmojiStore>().file_image(&item.path) {
                    Some(image) => picture(image, ObjectFit::Contain).into_any_element(),
                    None => div().into_any_element(),
                };
                div()
                    .id(("emoji-plan-row", index))
                    .w_full()
                    .rounded(px(theme::RADIUS))
                    .h(px(ROW_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .px(px(PADDING))
                    .when(focused, |this| this.bg(rgb(theme::SELECTED)))
                    .when(!locked, |this| {
                        this.cursor_pointer()
                            .hover(|style| style.bg(rgb(theme::FIELD)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.focus_planned(index, window, cx)
                            }))
                    })
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .overflow_hidden()
                            .size(px(PREVIEW))
                            .child(preview),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(rgb(if item.problem.is_some() {
                                theme::ERROR
                            } else {
                                theme::TEXT
                            }))
                            .child(item.label.clone()),
                    )
                    .child(
                        div()
                            .w(px(NAME_WIDTH))
                            .flex_none()
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(item.problem.clone().unwrap_or_else(|| item.file.clone())),
                    )
                    .child(
                        div()
                            .w(px(SIZE_WIDTH))
                            .flex_none()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(item.size.clone()),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn render_plan_editor(&self, plan: &Plan, cx: &mut Context<Self>) -> Option<AnyElement> {
        let index = plan
            .focused
            .filter(|_| !plan.uploading && plan.report.is_none())?;
        let item = plan.items.get(index)?;
        let typed = typed_shortcode(&self.shortcode, cx);
        let codes: Vec<&str> = plan
            .items
            .iter()
            .enumerate()
            .map(|(other, planned)| {
                if other == index {
                    typed.as_str()
                } else {
                    planned.shortcode.as_str()
                }
            })
            .collect();
        let problem = item_problem(item.image, item.bytes, &typed, &codes, &plan.existing);
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .p(px(PADDING))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::SURFACE))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .child(div().flex_1().min_w_0().child(self.shortcode.clone()))
                        .child(button(
                            "emoji-plan-save",
                            "Save",
                            ButtonKind::Primary,
                            true,
                            cx,
                            |this, _, cx| this.submit_editor(cx),
                        ))
                        .child(button(
                            "emoji-plan-remove",
                            "Remove from list",
                            ButtonKind::Plain,
                            true,
                            cx,
                            move |this, _, cx| {
                                if let View::Bulk(plan) = &mut this.view
                                    && index < plan.items.len()
                                {
                                    plan.items.remove(index);
                                    plan.focused = None;
                                    plan.validate();
                                }
                                cx.notify();
                            },
                        )),
                )
                .children(problem.map(|problem| {
                    div()
                        .text_size(px(theme::SMALL_TEXT_SIZE))
                        .text_color(rgb(theme::ERROR))
                        .child(problem)
                }))
                .into_any_element(),
        )
    }

    fn render_bulk_report(&self, report: &EditReport, cx: &mut Context<Self>) -> AnyElement {
        let failures: Vec<AnyElement> = report
            .failed
            .iter()
            .map(|(code, reason)| {
                div()
                    .truncate()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .child(format!(":{code}: {reason}"))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(div().text_color(rgb(theme::TEXT_SECONDARY)).child(
                match (&report.error, report.added.len(), report.failed.len()) {
                    (Some(_), _, _) => "Nothing was added.".to_string(),
                    (None, added, 0) => format!("Added {added} emoji."),
                    (None, added, failed) => format!("Added {added} emoji. {failed} failed:"),
                },
            ))
            .when(!failures.is_empty(), |this| {
                this.child(
                    div()
                        .id("emoji-plan-failures")
                        .max_h(px(FAILURE_LIST_HEIGHT))
                        .overflow_y_scroll()
                        .text_color(rgb(theme::ERROR))
                        .children(failures),
                )
            })
            .child(div().flex().child(button(
                "emoji-plan-done",
                "Done",
                ButtonKind::Primary,
                true,
                cx,
                |this, _, cx| {
                    this.view = View::Grid;
                    cx.notify();
                },
            )))
            .into_any_element()
    }

    fn focus_planned(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let View::Bulk(plan) = &mut self.view else {
            return;
        };
        let Some(item) = plan.items.get(index) else {
            return;
        };
        let code = item.shortcode.clone();
        plan.focused = Some(index);
        self.shortcode
            .update(cx, |input, cx| input.set_text(&code, window, cx));
        let focus = self.shortcode.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn submit_planned(&mut self, cx: &mut Context<Self>) -> bool {
        let typed = typed_shortcode(&self.shortcode, cx);
        let View::Bulk(plan) = &mut self.view else {
            return false;
        };
        if let Some(item) = plan.focused.and_then(|index| plan.items.get_mut(index)) {
            item.label = format!(":{typed}:").into();
            item.shortcode = typed;
            plan.focused = None;
            plan.validate();
            cx.notify();
        }
        true
    }

    fn upload(&mut self, cx: &mut Context<Self>) {
        let View::Bulk(plan) = &mut self.view else {
            return;
        };
        let files = plan.ready();
        if files.is_empty() {
            return;
        }
        plan.uploading = true;
        plan.focused = None;
        self.edit(vec![PackEdit::Upload(files)], cx);
    }
}

pub(super) fn size_label(bytes: u64) -> String {
    if bytes >= MEGABYTE {
        format!("{:.1} MB", bytes as f64 / MEGABYTE as f64)
    } else {
        format!("{} KB", bytes.div_ceil(KILOBYTE))
    }
}
