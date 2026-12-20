use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, div, prelude::*, rgb};

use crate::{
    logo,
    settings::{self, Settings},
    theme,
    ui::{ButtonKind, button},
};

use super::Root;

const WIDTH: f32 = 460.0;
const MARK_SIZE: f32 = 48.0;
const GAP: f32 = 16.0;
const SMALL_GAP: f32 = 8.0;
const LABEL_WIDTH: f32 = 80.0;
const DETAILS: &str = "https://kith.alessiodam.dev/privacy/#problem-reports";

impl Root {
    pub(super) fn render_consent(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if cx.global::<Settings>().problem_reports.is_some() {
            return None;
        }
        let text = |text: &'static str| div().whitespace_normal().child(text);
        let fact = |label: &'static str, value: &'static str| {
            div()
                .flex()
                .gap(px(SMALL_GAP))
                .child(
                    div()
                        .flex_none()
                        .w(px(LABEL_WIDTH))
                        .text_color(rgb(theme::MUTED))
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(text(value)))
        };
        Some(
            div()
                .id("crash-report-question")
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(GAP))
                .bg(rgb(theme::BACKGROUND))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(GAP))
                        .w(px(WIDTH))
                        .max_w_full()
                        .child(logo::mark(MARK_SIZE))
                        .child(
                            div()
                                .text_size(px(theme::PAGE_TITLE_TEXT_SIZE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::TEXT_BRIGHT))
                                .child("Help make Kith better?"),
                        )
                        .child(text(
                            "When Kith crashes, freezes or can't do something, it can send an anonymous report. That helps the development of Kith by a LOT, because without it nobody knows what went wrong.",
                        ))
                        .child(fact(
                            "Sent",
                            "What went wrong and where in the code, the version of Kith, and details of your system, like its version and your graphics card.",
                        ))
                        .child(fact(
                            "Never sent",
                            "Your messages, names, rooms, files and account.",
                        ))
                        .child(text(
                            "Reports go to our own server, not to an analytics company. You can change your mind in the settings under Privacy.",
                        ))
                        .child(
                            div()
                                .id("crash-report-details")
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .underline()
                                .cursor_pointer()
                                .on_click(|_, _, cx| cx.open_url(DETAILS))
                                .child("Read exactly what is sent"),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(SMALL_GAP))
                                .child(
                                    button("crash-reports-no", "No thanks", ButtonKind::Plain)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.answer(false, cx)),
                                        ),
                                )
                                .child(
                                    button(
                                        "crash-reports-yes",
                                        "Share reports",
                                        ButtonKind::Primary,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| this.answer(true, cx))),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    fn answer(&mut self, share: bool, cx: &mut Context<Self>) {
        let mut settings = cx.global::<Settings>().clone();
        settings.problem_reports = Some(share);
        if let Err(error) = settings.save() {
            self.toasts
                .error(format!("Couldn't save settings: {error}"), cx);
        }
        cx.set_global(settings);
        settings::apply_problem_reports(&self.client, share);
        self.choosing_look = true;
        cx.notify();
    }
}
