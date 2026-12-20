use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, SharedString, Window, anchored, deferred, div, prelude::*,
    rgb,
};
use kova_core::{PackRef, PackUsage, one_line, shortcode_problem, unique_shortcode};

use crate::{
    theme,
    ui::{self, ButtonKind, radio_row},
};

use super::copy::{CONTEXT, CloseCopyDialog, CopyDialog, PERSONAL, Stage, Target, choices, close};
use super::{
    EmojiStore,
    manager::{button, pack_name, problem_text, typed_shortcode},
    render_emoji,
};

const WIDTH: f32 = 360.0;
const WINDOW_MARGIN: f32 = 8.0;
const LAYER: usize = 3;
const GAP: f32 = 12.0;
const PREVIEW_SIZE: f32 = 48.0;
const LIST_HEIGHT: f32 = 200.0;
const ENCRYPTED: &str = "This was sent encrypted. Everybody who sees a pack can open its images, so it can't go into one.";

impl Render for CopyDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let encrypted = self.source.is_encrypted();
        let (form, ready) = if encrypted {
            (None, false)
        } else {
            let (form, ready) = self.render_form(cx);
            (Some(form), ready)
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(render_emoji(&self.source.emoji, PREVIEW_SIZE, cx))
            .children(form)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .child(
                        ui::button(
                            "emoji-copy-cancel",
                            if encrypted { "Close" } else { "Cancel" },
                            ButtonKind::Quiet,
                        )
                        .on_click(|_, window, cx| close(window, cx)),
                    )
                    .when(!encrypted, |this| {
                        this.child(button(
                            "emoji-copy-save",
                            if self.stage == Stage::Choosing {
                                "Copy"
                            } else {
                                "Copying"
                            },
                            ButtonKind::Primary,
                            ready,
                            cx,
                            |this, _, cx| this.submit(cx),
                        ))
                    }),
            )
            .into_any_element();
        let title = if self.source.image.usage == PackUsage::Sticker {
            "Copy this sticker to a pack"
        } else {
            "Copy this emoji to a pack"
        };
        let hint = if encrypted {
            ENCRYPTED
        } else {
            "Nothing is uploaded again."
        };
        deferred(
            anchored()
                .position(self.position)
                .snap_to_window_with_margin(px(WINDOW_MARGIN))
                .child(
                    ui::dialog(title, hint, body)
                        .occlude()
                        .w(px(WIDTH))
                        .track_focus(&self.focus)
                        .key_context(CONTEXT)
                        .on_action(|_: &CloseCopyDialog, window, cx| close(window, cx))
                        .on_mouse_down_out(|_, window, cx| close(window, cx))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                ),
        )
        .with_priority(LAYER)
    }
}

impl CopyDialog {
    fn render_targets(&self, target: &Target, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<(Target, SharedString)> = Vec::new();
        let (packs, rooms) = choices(cx);
        for pack in packs {
            let name = pack_name(pack);
            let label = match &pack.room_name {
                Some(room) if **room != *name => format!("{name}, {room}").into(),
                _ => name,
            };
            rows.push((Target::Pack(pack.pack.clone()), label));
        }
        if rows.is_empty() {
            rows.push((Target::Pack(PackRef::Personal), PERSONAL.into()));
        }
        for room in rooms {
            rows.push((
                Target::New(room.room_id.clone()),
                format!("New pack in {}", room.name).into(),
            ));
        }
        let mut list = div()
            .id("emoji-copy-targets")
            .flex()
            .flex_col()
            .max_h(px(LIST_HEIGHT))
            .overflow_y_scroll();
        for (index, (choice, label)) in rows.into_iter().enumerate() {
            let selected = choice == *target;
            list = list.child(
                radio_row(("emoji-copy-target", index), label, selected).on_click(
                    cx.listener(move |this, _, window, cx| this.choose(choice.clone(), window, cx)),
                ),
            );
        }
        let loading = cx
            .global::<EmojiStore>()
            .every_pack()
            .is_none_or(|library| library.partial);
        list.when(loading, |this| {
            this.child(
                div()
                    .px(px(GAP))
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child("Looking for your other packs"),
            )
        })
        .into_any_element()
    }

    fn render_form(&self, cx: &mut Context<Self>) -> (AnyElement, bool) {
        let target = self.target(cx);
        let codes = self.codes(&target, cx);
        let code = typed_shortcode(&self.code, cx);
        let is_taken = |code: &str| codes.iter().any(|(known, _)| **known == *code);
        let there = codes
            .iter()
            .find(|(_, key)| *key == self.source.emoji.key)
            .map(|(known, _)| known.clone());
        let problem = shortcode_problem(&code, is_taken(&code));
        let note: Option<(SharedString, u32)> = if let Some(error) = &self.error {
            Some((error.clone(), theme::ERROR))
        } else if let Some(known) = &there {
            let text = format!("It is already in this pack as :{}:.", one_line(known));
            Some((text.into(), theme::MUTED))
        } else {
            problem.map(|problem| (problem_text(problem, &code), theme::ERROR))
        };
        let free = (there.is_none() && is_taken(&code))
            .then(|| unique_shortcode(&code, |candidate| is_taken(candidate)));
        let known = cx.global::<EmojiStore>().every_pack().is_some();
        let ready = known && there.is_none() && problem.is_none() && self.stage == Stage::Choosing;
        let form = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(self.code.clone())
            .children(note.map(|(text, color)| {
                div()
                    .whitespace_normal()
                    .text_size(px(theme::LABEL_TEXT_SIZE))
                    .text_color(rgb(color))
                    .child(text)
            }))
            .children(free.map(|free| {
                let name = free.clone();
                div().flex().child(
                    ui::button(
                        "emoji-copy-free",
                        format!("Use :{free}:"),
                        ButtonKind::Plain,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.code
                            .update(cx, |input, cx| input.set_text(&name, window, cx))
                    })),
                )
            }))
            .child(self.render_targets(&target, cx))
            .when(matches!(target, Target::New(_)), |this| {
                this.child(self.pack_name.clone())
            })
            .into_any_element();
        (form, ready)
    }
}
