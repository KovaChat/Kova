use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, div, prelude::*, rgb};

use crate::{
    icons::{self, Icon},
    logo, theme,
};

use super::{
    Settings,
    about::{NEW_BUG, SOURCE},
    controls::{Page, button, group, page, row},
    pages::render_problem_reports,
    view::SettingsView,
};

const SPONSORS: &str = "https://github.com/sponsors/alessiodam";
const KO_FI: &str = "https://ko-fi.com/alessiodam";
const GAP: f32 = 12.0;
const PADDING: f32 = 20.0;
const CARD_MIN_WIDTH: f32 = 220.0;
const MARK_SIZE: f32 = 40.0;
const ICON_SIZE: f32 = 22.0;
const SECTION_GAP: f32 = 24.0;

impl SettingsView {
    pub(super) fn render_support(&self, cx: &mut Context<Self>) -> Page {
        let settings = cx.global::<Settings>().clone();
        page(
            "Support Kith",
            "Kith is free, open source and has no ads or trackers. Donations keep it that way.",
            vec![
                intro(),
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(GAP))
                    .pb(px(SECTION_GAP))
                    .child(way(
                        icons::HEART,
                        "GitHub Sponsors",
                        "Give monthly or once with your GitHub account.",
                        button(
                            "donate-sponsors",
                            "Sponsor on GitHub",
                            true,
                            Box::new(|_, _, _, cx| cx.open_url(SPONSORS)),
                            cx,
                        ),
                    ))
                    .child(way(
                        icons::STAR,
                        "Ko-fi",
                        "Give once by card or PayPal. You don't need an account.",
                        button(
                            "donate-ko-fi",
                            "Open Ko-fi",
                            false,
                            Box::new(|_, _, _, cx| cx.open_url(KO_FI)),
                            cx,
                        ),
                    ))
                    .into_any_element(),
                group(
                    "Where the money goes",
                    vec![
                        row(
                            "Servers",
                            "The push server for phones, the call server and the website.",
                            div().into_any_element(),
                        ),
                        row(
                            "Time",
                            "More features, faster fixes and support for more platforms.",
                            div().into_any_element(),
                        ),
                    ],
                ),
                group(
                    "Other ways to help",
                    vec![
                        render_problem_reports(&settings, cx),
                        row(
                            "Report a bug",
                            "Tell us what went wrong, so it gets fixed.",
                            button(
                                "support-bug",
                                "Report a bug",
                                false,
                                Box::new(|_, _, _, cx| cx.open_url(NEW_BUG)),
                                cx,
                            ),
                        ),
                        row(
                            "Star Kith on GitHub",
                            "It helps other people find Kith.",
                            button(
                                "support-star",
                                "Open GitHub",
                                false,
                                Box::new(|_, _, _, cx| cx.open_url(SOURCE)),
                                cx,
                            ),
                        ),
                    ],
                ),
            ],
        )
    }
}

fn intro() -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(PADDING))
        .mb(px(SECTION_GAP))
        .p(px(PADDING))
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::SURFACE))
        .child(div().flex_none().child(logo::mark(MARK_SIZE)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP / 3.0))
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT_BRIGHT))
                        .child("Thank you for using Kith"),
                )
                .child(
                    div()
                        .whitespace_normal()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child("Every donation, big or small, goes into Kith and helps it grow."),
                ),
        )
        .into_any_element()
}

fn way(
    icon: Icon,
    title: &'static str,
    text: &'static str,
    action: AnyElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(CARD_MIN_WIDTH))
        .gap(px(GAP))
        .p(px(PADDING))
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::FIELD))
        .child(
            div()
                .text_color(rgb(theme::ACCENT))
                .child(icon.size(ICON_SIZE)),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(title),
        )
        .child(
            div()
                .flex_1()
                .whitespace_normal()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(text),
        )
        .child(div().flex().child(action))
}
