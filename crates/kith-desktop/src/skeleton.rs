use std::{borrow::Cow, ops::Range, time::Duration};

use crate::zoom::px;
use gpui::{
    AnyElement, App, AssetSource, Easing, Result, SharedString, Svg, TimedTransformation,
    Transformation, div, prelude::*, rgb, svg,
};

use crate::{avatar, motion, theme};

const PERIOD: Duration = Duration::from_millis(1800);
const MAX_FPS: f32 = 20.0;
const FADED: f32 = 0.35;
const MESSAGE_WIDTH: f32 = 360.0;
const MESSAGE_HEIGHT: f32 = 40.0;
const MESSAGE_PADDING: f32 = 20.0;
const MESSAGE_GAP: f32 = 14.0;
const MESSAGE_ROWS: usize = 12;
const MEMBER_WIDTH: f32 = 160.0;
const MEMBER_HEIGHT: f32 = 24.0;
const MEMBER_PADDING: f32 = 12.0;
const MEMBER_GAP: f32 = 8.0;
const MEMBER_ROWS: usize = 12;
const MEMBER_NAME_HEIGHT: f32 = 8.0;
const SPINNER_SIZE: f32 = 20.0;
const SPINNER_TURN: Duration = Duration::from_millis(900);
const SPINNER_MAX_FPS: f32 = 60.0;

const SHAPES: [(&str, &[u8]); 7] = [
    (
        "skeleton/message-1.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 40"><rect width="36" height="36" rx="9"/><rect x="48" y="2" width="88" height="10"/><rect x="48" y="20" width="280" height="8"/><rect x="48" y="32" width="184" height="8"/></svg>"#,
    ),
    (
        "skeleton/message-2.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 40"><rect width="36" height="36" rx="9"/><rect x="48" y="2" width="64" height="10"/><rect x="48" y="20" width="224" height="8"/></svg>"#,
    ),
    (
        "skeleton/message-3.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 40"><rect width="36" height="36" rx="9"/><rect x="48" y="2" width="112" height="10"/><rect x="48" y="20" width="304" height="8"/><rect x="48" y="32" width="120" height="8"/></svg>"#,
    ),
    (
        "skeleton/member-1.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 24"><rect width="24" height="24" rx="6"/><rect x="32" y="8" width="72" height="8"/></svg>"#,
    ),
    (
        "skeleton/member-2.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 24"><rect width="24" height="24" rx="6"/><rect x="32" y="8" width="104" height="8"/></svg>"#,
    ),
    (
        "skeleton/member-3.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 24"><rect width="24" height="24" rx="6"/><rect x="32" y="8" width="56" height="8"/></svg>"#,
    ),
    (
        "skeleton/spinner.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="3"><circle cx="12" cy="12" r="10" stroke-opacity="0.25"/><path d="M12 2a10 10 0 0 1 10 10" stroke-linecap="round"/></svg>"#,
    ),
];
const MESSAGES: Range<usize> = 0..3;
const MEMBERS: Range<usize> = 3..6;
const SPINNER: usize = 6;

const SVG_TEXT_FONT: &str = "fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf";

pub struct Shapes;

impl AssetSource for Shapes {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == SVG_TEXT_FONT {
            return Ok(Some(Cow::Borrowed(theme::TEXT_FONT_FILE)));
        }
        Ok(SHAPES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

fn pulse(shape: usize, color: u32) -> Svg {
    svg()
        .path(SHAPES[shape].0)
        .flex_none()
        .text_color(rgb(color))
        .with_timed_transformation(
            TimedTransformation::new(PERIOD)
                .from(Transformation::alpha(FADED))
                .to(Transformation::alpha(1.0))
                .with_alpha_easing(Easing::EaseInOut)
                .alternate()
                .with_max_fps(MAX_FPS),
        )
}

pub fn messages() -> AnyElement {
    div()
        .flex()
        .flex_col()
        .justify_end()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .gap(px(MESSAGE_GAP))
        .p(px(MESSAGE_PADDING))
        .children(MESSAGES.cycle().take(MESSAGE_ROWS).map(|shape| {
            pulse(shape, theme::SELECTED)
                .w(px(MESSAGE_WIDTH))
                .h(px(MESSAGE_HEIGHT))
        }))
        .into_any_element()
}

pub fn members() -> AnyElement {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .gap(px(MEMBER_GAP))
        .p(px(MEMBER_PADDING))
        .children(MEMBERS.cycle().take(MEMBER_ROWS).map(|shape| {
            pulse(shape, theme::SELECTED)
                .w(px(MEMBER_WIDTH))
                .h(px(MEMBER_HEIGHT))
        }))
        .into_any_element()
}

pub fn member_row(avatar: f32, height: f32) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(MEMBER_GAP))
        .h(px(height))
        .px(px(MEMBER_GAP))
        .child(
            div()
                .size(px(avatar))
                .rounded(px(avatar::radius(avatar)))
                .bg(rgb(theme::FIELD)),
        )
        .child(
            div()
                .w(px(MEMBER_WIDTH / 2.0))
                .h(px(MEMBER_NAME_HEIGHT))
                .bg(rgb(theme::FIELD)),
        )
        .into_any_element()
}

pub fn spinner(cx: &App) -> Svg {
    let ring = pulse(SPINNER, theme::TEXT_SECONDARY).size(px(SPINNER_SIZE));
    if !motion::enabled(cx) {
        return ring;
    }
    ring.with_timed_transformation(
        TimedTransformation::rotation(SPINNER_TURN, Transformation::default())
            .with_max_fps(SPINNER_MAX_FPS),
    )
}
