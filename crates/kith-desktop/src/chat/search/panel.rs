use std::{ops::Range, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, SharedString, StyledText, div, list,
    prelude::*, rgb,
};
use jiff::tz::TimeZone;
use kith_core::{SearchHit, SearchHitKind};

use crate::{
    avatar::Avatar,
    chat::{ChatView, format_time},
    icons::{self, Icon},
    people, theme,
    ui::{ButtonKind, button, choice},
};

use super::{Scope, Status};

const PADDING: f32 = 12.0;
const GAP: f32 = 4.0;
const AVATAR_SIZE: f32 = 32.0;
const TEXT_LINES: usize = 3;
const FORMAT_24: &str = "%-d %b %Y %H:%M";
const FORMAT_12: &str = "%-d %b %Y %-I:%M %p";
const SCOPES: [(Scope, &str); 3] = [
    (Scope::Room, "This room"),
    (Scope::Space, "This space"),
    (Scope::All, "All rooms"),
];

pub struct ResultRow {
    room_id: Arc<str>,
    event_id: Arc<str>,
    room_name: SharedString,
    sender_id: Arc<str>,
    sender_name: SharedString,
    sender_color: u32,
    avatar: Avatar,
    time: SharedString,
    icon: Option<Icon>,
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
}

impl ResultRow {
    pub fn new(
        hit: SearchHit,
        room_name: SharedString,
        zone: &TimeZone,
        clock_24h: bool,
        words: &[String],
    ) -> Self {
        let highlights = marked(&hit.text, words);
        let format = if clock_24h { FORMAT_24 } else { FORMAT_12 };
        Self {
            avatar: Avatar::new(&hit.sender_id, hit.sender_avatar),
            sender_color: theme::sender_color(&hit.sender_id),
            time: format_time(hit.timestamp_ms, format, zone),
            icon: match hit.kind {
                SearchHitKind::Text => None,
                SearchHitKind::Image => Some(icons::IMAGE),
                SearchHitKind::File => Some(icons::FILE),
            },
            room_id: hit.room_id,
            event_id: hit.event_id,
            room_name,
            sender_id: hit.sender_id,
            sender_name: hit.sender_name.into(),
            text: hit.text.into(),
            highlights,
        }
    }
}

pub fn marked(text: &str, words: &[String]) -> Vec<(Range<usize>, HighlightStyle)> {
    let style = HighlightStyle {
        color: Some(rgb(theme::TEXT_BRIGHT).into()),
        background_color: Some(rgb(theme::SELECTED).into()),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..HighlightStyle::default()
    };
    matched_ranges(text, words)
        .into_iter()
        .map(|range| (range, style))
        .collect()
}

fn matched_ranges(text: &str, words: &[String]) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (start, _) in text.char_indices() {
        let rest = &text[start..];
        let longest = words
            .iter()
            .filter_map(|word| match_length(rest, word))
            .max();
        if let Some(length) = longest {
            let range = start..start + length;
            match ranges.last_mut() {
                Some(last) if last.end >= range.start => last.end = last.end.max(range.end),
                _ => ranges.push(range),
            }
        }
    }
    ranges
}

fn match_length(text: &str, word: &str) -> Option<usize> {
    if word.is_empty() {
        return None;
    }
    let mut chars = text.char_indices();
    for expected in word.chars() {
        let (_, character) = chars.next()?;
        if !character.to_lowercase().eq(expected.to_lowercase()) {
            return None;
        }
    }
    Some(chars.next().map_or(text.len(), |(end, _)| end))
}

impl ChatView {
    pub fn render_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(panel) = &self.search.panel else {
            return div().into_any_element();
        };
        let message = match (&panel.status, panel.rows.is_empty()) {
            (Status::Loading, true) => Some(("Searching", theme::MUTED)),
            (Status::Ready, true) if panel.more => None,
            (Status::Ready, true) => Some((
                "No messages match. Try other words or fewer filters.",
                theme::MUTED,
            )),
            (Status::Failed(_), _) => None,
            (_, false) => None,
        };
        let failure = match &panel.status {
            Status::Failed(text) => Some(text.clone()),
            _ => None,
        };
        let keep_looking =
            matches!(panel.status, Status::Ready) && panel.rows.is_empty() && panel.more;
        let loading_more = matches!(panel.status, Status::Loading) && !panel.rows.is_empty();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children((!panel.names_rooms).then(|| self.render_scopes(cx)))
            .when_some(message, |this, (text, color)| {
                this.child(div().p(px(PADDING)).text_color(rgb(color)).child(text))
            })
            .when(keep_looking, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(GAP * 2.0))
                        .p(px(PADDING))
                        .child("Nothing in the newest messages. Older ones are not searched yet.")
                        .child(
                            button("keep-looking", "Keep looking", ButtonKind::Plain)
                                .on_click(cx.listener(|this, _, _, cx| this.keep_looking(cx))),
                        ),
                )
            })
            .when_some(failure, |this, text| {
                this.child(
                    div()
                        .p(px(PADDING))
                        .text_color(rgb(theme::ERROR))
                        .child(text),
                )
            })
            .child(
                list(
                    panel.list.clone(),
                    cx.processor(|this, index: usize, _, cx| this.render_result(index, cx)),
                )
                .flex_1()
                .min_h_0(),
            )
            .when(loading_more, |this| {
                this.child(
                    div()
                        .flex_none()
                        .p(px(PADDING))
                        .text_size(px(theme::SMALL_TEXT_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child("Loading more results"),
                )
            })
            .into_any_element()
    }

    fn render_scopes(&self, cx: &mut Context<Self>) -> AnyElement {
        let has_space = self.place.space().is_some();
        div()
            .flex()
            .flex_none()
            .gap(px(GAP))
            .px(px(PADDING))
            .pt(px(PADDING))
            .pb(px(GAP * 2.0))
            .children(
                SCOPES
                    .into_iter()
                    .filter(|(scope, _)| has_space || *scope != Scope::Space)
                    .map(|(scope, label)| {
                        choice(label, label, self.search.scope == scope).on_click(
                            cx.listener(move |this, _, _, cx| this.set_search_scope(scope, cx)),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_result(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self
            .search
            .panel
            .as_ref()
            .and_then(|panel| panel.rows.get(index))
        else {
            return div().into_any_element();
        };
        let (room_id, event_id) = (row.room_id.clone(), row.event_id.clone());
        div()
            .id(("search-result", index))
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .px(px(PADDING))
            .py(px(PADDING / 2.0))
            .rounded(px(theme::RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::FIELD)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_result(room_id.clone(), event_id.clone(), window, cx);
                this.jumped_from_side(cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .min_w_0()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child(icons::CHANNEL)
                    .child(div().min_w_0().truncate().child(row.room_name.clone())),
            )
            .child(
                div()
                    .flex()
                    .gap(px(GAP * 2.0))
                    .child(self.avatars.render(&row.avatar, AVATAR_SIZE))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(GAP / 2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(GAP * 2.0))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(row.sender_color))
                                            .child(people::name(
                                                &row.sender_id,
                                                row.sender_name.clone(),
                                                cx,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(theme::SMALL_TEXT_SIZE))
                                            .pb(theme::lift(theme::SMALL_TEXT_SIZE))
                                            .text_color(rgb(theme::MUTED))
                                            .child(row.time.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(GAP))
                                    .text_color(rgb(theme::TEXT))
                                    .children(row.icon.map(|icon| {
                                        div().flex_none().text_color(rgb(theme::MUTED)).child(icon)
                                    }))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .line_clamp(TEXT_LINES)
                                            .text_ellipsis()
                                            .child(
                                                StyledText::new(row.text.clone())
                                                    .with_highlights(row.highlights.clone()),
                                            ),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matched_words_are_found_case_insensitively_and_merged() {
        let words = ["lunch".to_owned(), "at".to_owned()];
        assert_eq!(
            matched_ranges("Lunch AT noon, lunch?", &words),
            vec![0..5, 6..8, 15..20]
        );
        assert_eq!(
            matched_ranges("Café", &["café".to_owned()]),
            vec![0.."Café".len()]
        );
        assert_eq!(
            matched_ranges("chat", &["hat".to_owned(), "at".to_owned()]),
            vec![1..4]
        );
        assert!(matched_ranges("nothing", &["else".to_owned()]).is_empty());
    }
}
