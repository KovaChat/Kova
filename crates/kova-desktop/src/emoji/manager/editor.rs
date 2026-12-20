use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Window, div, prelude::*, rgb};
use kova_core::{ManagedPack, PackEdit, ShortcodeProblem, shortcode_problem};

use crate::{
    emoji::render_emoji,
    icons, theme,
    ui::{ButtonKind, icon_button},
};

use super::{Confirm, EmojiManager, GAP, PADDING, button, problem_text, typed_shortcode};

const EDITOR_EMOJI: f32 = 40.0;

impl EmojiManager {
    pub(super) fn render_editor(
        &self,
        pack: &ManagedPack,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let code = self.focused.as_ref()?;
        let entry = pack.entries.iter().find(|entry| entry.shortcode == *code)?;
        let editable = pack.editable;
        let problem = self.editor_problem(cx);
        let typed = typed_shortcode(&self.shortcode, cx);
        let replace = code.clone();
        let row = div().flex().items_center().gap(px(GAP)).child(render_emoji(
            &entry.emoji,
            EDITOR_EMOJI,
            cx,
        ));
        let row = if !editable {
            row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(format!(":{code}:")))
                    .children(entry.image.body.clone().map(|body| {
                        div()
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(body.to_string())
                    })),
            )
        } else if self.confirm == Some(Confirm::Focused) {
            row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(format!("Delete :{code}: for everyone?")),
            )
            .child(button(
                "emoji-delete-no",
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
                "emoji-delete-yes",
                "Delete",
                ButtonKind::Danger,
                true,
                cx,
                |this, _, cx| {
                    if let Some(code) = this.focused.take() {
                        this.edit(vec![PackEdit::Remove(vec![code])], cx);
                    }
                },
            ))
        } else {
            row.child(div().flex_1().min_w_0().child(self.shortcode.clone()))
                .child(div().flex_1().min_w_0().child(self.body.clone()))
                .child(button(
                    "emoji-save",
                    "Save",
                    ButtonKind::Primary,
                    problem.is_none(),
                    cx,
                    |this, _, cx| this.submit_editor(cx),
                ))
                .child(
                    icon_button("emoji-replace", icons::IMAGE, "Replace image").on_click(
                        cx.listener(move |this, _, _, cx| {
                            let shortcode = replace.clone();
                            this.pick_image(
                                move |this, path, cx| {
                                    this.edit(vec![PackEdit::ReplaceImage { shortcode, path }], cx)
                                },
                                cx,
                            )
                        }),
                    ),
                )
                .child(
                    icon_button("emoji-delete", icons::DELETE, "Delete").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.confirm = Some(Confirm::Focused);
                            cx.notify();
                        },
                    )),
                )
        };
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .p(px(PADDING))
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .child(row.child(
                    icon_button("emoji-editor-close", icons::CLOSE, "Close").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.focused = None;
                            this.confirm = None;
                            cx.notify();
                        },
                    )),
                ))
                .children(problem.map(|problem| {
                    div()
                        .text_size(px(theme::SMALL_TEXT_SIZE))
                        .text_color(rgb(theme::ERROR))
                        .child(problem_text(problem, &typed))
                }))
                .into_any_element(),
        )
    }

    pub(super) fn focus_emoji(
        &mut self,
        code: Arc<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let body = self
            .current()
            .and_then(|pack| pack.entries.iter().find(|entry| entry.shortcode == code))
            .and_then(|entry| entry.image.body.clone())
            .unwrap_or_default();
        self.shortcode
            .update(cx, |input, cx| input.set_text(&code, window, cx));
        self.body
            .update(cx, |input, cx| input.set_text(&body, window, cx));
        self.focused = Some(code);
        self.confirm = None;
        cx.notify();
    }

    fn editor_problem(&self, cx: &Context<Self>) -> Option<ShortcodeProblem> {
        let focused = self.focused.as_deref()?;
        let typed = typed_shortcode(&self.shortcode, cx);
        if typed == focused {
            return None;
        }
        let taken = self
            .current()
            .is_some_and(|pack| pack.entries.iter().any(|entry| *entry.shortcode == typed));
        shortcode_problem(&typed, taken)
    }

    pub(super) fn submit_editor(&mut self, cx: &mut Context<Self>) {
        if self.submit_planned(cx) {
            return;
        }
        let Some(code) = self.focused.clone() else {
            return;
        };
        let Some(pack) = self.current().filter(|pack| pack.editable) else {
            return;
        };
        let Some(entry) = pack.entries.iter().find(|entry| entry.shortcode == code) else {
            return;
        };
        if self.editor_problem(cx).is_some() {
            return;
        }
        let typed = typed_shortcode(&self.shortcode, cx);
        let body = self.body.read(cx).text().trim().to_string();
        let mut edits = Vec::new();
        if body != entry.image.body.as_deref().unwrap_or_default() {
            edits.push(PackEdit::SetBody {
                shortcode: code.clone(),
                body,
            });
        }
        if typed != *code {
            edits.push(PackEdit::RenameEmoji {
                from: code.clone(),
                to: typed.clone(),
            });
            let renamed: Arc<str> = typed.into();
            if self.checked.remove(&code) {
                self.checked.insert(renamed.clone());
            }
            self.focused = Some(renamed);
        }
        if !edits.is_empty() {
            self.edit(edits, cx);
        }
    }
}
