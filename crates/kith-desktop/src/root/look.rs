use crate::zoom::px;
use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*, rgb};
use jiff::tz::TimeZone;

use crate::{
    avatar,
    settings::{self, Settings},
    theme,
    ui::{ButtonKind, button, choice},
};

use super::Root;

const WIDTH: f32 = 520.0;
const GAP: f32 = 16.0;
const SMALL_GAP: f32 = 8.0;
const LABEL_WIDTH: f32 = 140.0;
const PREVIEW_AVATAR: f32 = 36.0;
const COMFORTABLE_GAP: f32 = 16.0;
const COMPACT_GAP: f32 = 6.0;
const AT_14_05: u64 = (14 * 3600 + 5 * 60) * 1000;
const AT_14_07: u64 = (14 * 3600 + 7 * 60) * 1000;
const ZOOMS: [u16; 4] = [90, 100, 110, 120];
const PREVIEW: [(&str, &str, u64, &str); 2] = [
    (
        "@maya:example.org",
        "Maya",
        AT_14_05,
        "Did you see the photos from the trip?",
    ),
    (
        "@leo:example.org",
        "Leo",
        AT_14_07,
        "Yes! The one at the lake is my favorite.",
    ),
];

impl Root {
    pub(super) fn render_look(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.choosing_look {
            return None;
        }
        let settings = cx.global::<Settings>().clone();
        let option = |label: &'static str, choices: Vec<AnyElement>| {
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(
                    div()
                        .flex_none()
                        .w(px(LABEL_WIDTH))
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(label),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(SMALL_GAP))
                        .children(choices),
                )
        };
        let pick = |id: &'static str,
                    label: &'static str,
                    selected: bool,
                    apply: fn(&mut Settings),
                    cx: &mut Context<Self>| {
            choice(id, label, selected)
                .tab_index(0)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Err(error) = settings::change(apply, cx) {
                        this.toasts
                            .error(format!("Couldn't save settings: {error}"), cx);
                    }
                    cx.notify();
                }))
                .into_any_element()
        };
        let zooms = ZOOMS
            .into_iter()
            .map(|zoom| {
                choice(
                    ("look-zoom", usize::from(zoom)),
                    format!("{zoom}%"),
                    settings.zoom == zoom,
                )
                .tab_index(0)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Err(error) = settings::change(|settings| settings.zoom = zoom, cx) {
                        this.toasts
                            .error(format!("Couldn't save settings: {error}"), cx);
                    }
                    cx.notify();
                }))
                .into_any_element()
            })
            .collect();
        Some(
            div()
                .id("look-question")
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
                        .id("look-content")
                        .flex()
                        .flex_col()
                        .gap(px(GAP))
                        .w(px(WIDTH))
                        .max_w_full()
                        .max_h_full()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .text_size(px(theme::PAGE_TITLE_TEXT_SIZE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::TEXT_BRIGHT))
                                .child("How should Kith look?"),
                        )
                        .child(
                            div()
                                .whitespace_normal()
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .child("Pick what feels right. The preview changes as you choose, and you can change all of it later in the settings under Appearance."),
                        )
                        .child(preview(&settings))
                        .child(option(
                            "Messages",
                            vec![
                                pick("look-comfortable", "Comfortable", !settings.compact, |settings| settings.compact = false, cx),
                                pick("look-compact", "Compact", settings.compact, |settings| settings.compact = true, cx),
                            ],
                        ))
                        .child(option(
                            "Profile pictures",
                            vec![
                                pick("look-squares", "Rounded squares", !settings.round_avatars, |settings| settings.round_avatars = false, cx),
                                pick("look-circles", "Circles", settings.round_avatars, |settings| settings.round_avatars = true, cx),
                            ],
                        ))
                        .child(option("Zoom", zooms))
                        .child(option(
                            "Clock",
                            vec![
                                pick("look-12h", "2:05 PM", !settings.clock_24h, |settings| settings.clock_24h = false, cx),
                                pick("look-24h", "14:05", settings.clock_24h, |settings| settings.clock_24h = true, cx),
                            ],
                        ))
                        .child(
                            div().flex().justify_end().child(
                                button("look-done", "Start using Kith", ButtonKind::Primary)
                                    .tab_index(0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.choosing_look = false;
                                        cx.notify();
                                    })),
                            ),
                        ),
                )
                .into_any_element(),
        )
    }
}

fn preview(settings: &Settings) -> Div {
    let gap = if settings.compact {
        COMPACT_GAP
    } else {
        COMFORTABLE_GAP
    };
    div()
        .flex()
        .flex_col()
        .gap(px(gap))
        .p(px(GAP))
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::SURFACE))
        .children(PREVIEW.map(|(user_id, name, time, text)| {
            let color = theme::sender_color(user_id);
            div()
                .flex()
                .gap(px(SMALL_GAP * 1.5))
                .when(settings.show_avatars, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(PREVIEW_AVATAR))
                            .rounded(px(avatar::radius(PREVIEW_AVATAR)))
                            .bg(rgb(color))
                            .text_color(rgb(theme::ON_ACCENT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(&name[..1]),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(SMALL_GAP))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(color))
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::SMALL_TEXT_SIZE))
                                        .text_color(rgb(theme::MUTED))
                                        .child(crate::chat::time_label(
                                            time,
                                            &TimeZone::UTC,
                                            settings.clock_24h,
                                        )),
                                ),
                        )
                        .child(div().text_color(rgb(theme::TEXT)).child(text)),
                )
        }))
}
