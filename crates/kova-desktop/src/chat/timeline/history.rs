use std::{cell::Cell, ops::Range, rc::Rc};

use crate::zoom::px;
use gpui::{
    AnyElement, Bounds, Context, HighlightStyle, ListOffset, ListState, Pixels, SharedString,
    StrikethroughStyle, StyledText, canvas, div, prelude::*, rgb,
};
use jiff::tz::TimeZone;
use kova_core::{MessageCommand, MessageId, Revision};

use crate::{
    chat::{ChatView, compose::Compose, player::Spot, thread::THREAD_ROWS},
    settings::Settings,
    theme,
};

use super::{MessageRow, Row, content::action, format_time, time_format};

const FIRST_SHOWN: usize = 3;
const GAP: f32 = 8.0;
const VERSION_GAP: f32 = 1.0;
const STRIKE: f32 = 1.0;
const DAY_FORMAT: &str = "%F";
const DAY_TIME_FORMAT_24: &str = "%-d %B, %H:%M";
const DAY_TIME_FORMAT_12: &str = "%-d %B, %-I:%M %p";
const ONLY_FORMATTING: &str = "Only the formatting changed.";
const NOT_AVAILABLE: &str = "Your homeserver has no earlier version of this message.";

pub struct History {
    spot: Spot,
    text: SharedString,
    shown: Option<Page>,
    next: Option<Page>,
    height: Rc<Cell<Pixels>>,
}

#[derive(Clone)]
struct Page {
    versions: Rc<[Version]>,
    note: Option<&'static str>,
    all: bool,
}

struct Version {
    time: SharedString,
    text: SharedString,
    replaced: Vec<Range<usize>>,
}

impl History {
    pub fn is_in_thread(&self) -> bool {
        self.spot.in_thread()
    }
}

impl Page {
    fn new(revisions: &[Revision], row: &MessageRow, zone: &TimeZone, clock_24h: bool) -> Self {
        let day = |timestamp_ms| format_time(timestamp_ms, DAY_FORMAT, zone);
        let sent = day(row.timestamp_ms);
        let versions: Rc<[Version]> = revisions
            .windows(2)
            .filter(|pair| pair[0].text != pair[1].text)
            .map(|pair| {
                let timestamp_ms = pair[0].timestamp_ms;
                let format = match (day(timestamp_ms) == sent, clock_24h) {
                    (true, _) => time_format(clock_24h),
                    (false, true) => DAY_TIME_FORMAT_24,
                    (false, false) => DAY_TIME_FORMAT_12,
                };
                Version {
                    time: format_time(timestamp_ms, format, zone),
                    text: pair[0].text.clone().into(),
                    replaced: pair[0].replaced.clone(),
                }
            })
            .collect();
        let note = match (revisions.len(), versions.is_empty()) {
            (0 | 1, _) => Some(NOT_AVAILABLE),
            (_, true) => Some(ONLY_FORMATTING),
            (_, false) => None,
        };
        Self {
            versions,
            note,
            all: false,
        }
    }

    fn older(&self) -> usize {
        if self.all {
            0
        } else {
            self.versions.len().saturating_sub(FIRST_SHOWN)
        }
    }

    fn render(&self, spot: &Spot, index: usize, cx: &mut Context<ChatView>) -> AnyElement {
        let older = self.older();
        let spot = spot.clone();
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(VERSION_GAP))
            .pb(px(VERSION_GAP))
            .text_color(rgb(theme::MUTED))
            .children(self.note)
            .when(older > 0, |this| {
                this.child(div().flex().text_size(px(theme::SMALL_TEXT_SIZE)).child(
                    action(("older-edits", index), format!("Show {older} older")).on_click(
                        cx.listener(move |this, _, _, cx| this.show_older_edits(&spot, cx)),
                    ),
                ))
            })
            .children(self.versions[older..].iter().map(Version::render))
            .into_any_element()
    }
}

impl Version {
    fn render(&self) -> AnyElement {
        let struck = HighlightStyle {
            color: Some(rgb(theme::ERROR).into()),
            strikethrough: Some(StrikethroughStyle {
                thickness: px(STRIKE),
                color: None,
            }),
            ..HighlightStyle::default()
        };
        let marks = self.replaced.iter().map(|range| (range.clone(), struck));
        div()
            .flex()
            .items_baseline()
            .gap(px(GAP))
            .child(
                div()
                    .min_w_0()
                    .whitespace_normal()
                    .child(StyledText::new(self.text.clone()).with_highlights(marks)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::DIM))
                    .child(self.time.clone()),
            )
            .into_any_element()
    }
}

pub fn label(view: &ChatView, spot: &Spot) -> &'static str {
    match view.histories.iter().find(|history| &history.spot == spot) {
        None => "Edited",
        Some(history) if history.shown.is_some() => "Hide edits",
        Some(_) => "Loading edits",
    }
}

pub fn render(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    if !row.edited {
        return None;
    }
    let spot = Spot::new(&row.id, index);
    let history = view.histories.iter().find(|history| history.spot == spot)?;
    let shown = history.shown.as_ref().map(|page| {
        let height = history.height.clone();
        div()
            .id(("edits", index))
            .relative()
            .w_full()
            .child(page.render(&spot, index, cx))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, _| height.set(bounds.size.height),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
    });
    let next = history.next.as_ref().map(|page| {
        let (view, measured) = (cx.entity().downgrade(), spot.clone());
        div()
            .id(("next-edits", index))
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .invisible()
            .child(page.render(&spot, index, cx))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        cx.defer(move |cx| {
                            let _ = view.update(cx, |view, cx| {
                                view.edits_measured(&measured, bounds.size.height, cx)
                            });
                        })
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
    });
    Some(
        div()
            .relative()
            .w_full()
            .children(shown)
            .children(next)
            .into_any_element(),
    )
}

pub(super) fn grow_upward(list: &ListState, index: usize, by: Pixels) {
    let top = list
        .bounds_for_item(index)
        .map(|bounds| bounds.top() - list.viewport_bounds().top() - by);
    list.remeasure_items(index..index + 1);
    let Some(top) = top.filter(|_| !list.is_following_tail()) else {
        return;
    };
    list.scroll_to(ListOffset {
        item_ix: index,
        offset_in_item: (-top).max(px(0.0)),
    });
    if top > px(0.0) {
        list.scroll_by(-top);
    }
}

impl ChatView {
    pub fn toggle_edits(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(Row::Message(message)) = self.row_at(row) else {
            return;
        };
        let spot = Spot::new(&message.id, row);
        if let Some(open) = self
            .histories
            .iter()
            .position(|history| history.spot == spot)
        {
            self.fold_edits(open, cx);
            return;
        }
        let (id, text) = (message.id.clone(), message.plain.clone());
        self.histories.push(History {
            spot,
            text,
            shown: None,
            next: None,
            height: Rc::default(),
        });
        self.client.message(MessageCommand::LoadEdits(id));
        cx.notify();
    }

    pub fn fold_last_edits(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(last) = self.histories.len().checked_sub(1) else {
            return false;
        };
        if !matches!(self.compose, Compose::New) {
            return false;
        }
        self.fold_edits(last, cx);
        true
    }

    fn fold_edits(&mut self, open: usize, cx: &mut Context<Self>) {
        let history = self.histories.remove(open);
        self.grow_row(&history.spot, -history.height.get());
        cx.notify();
    }

    fn show_older_edits(&mut self, spot: &Spot, cx: &mut Context<Self>) {
        if let Some(history) = self.history(spot) {
            history.next = history.shown.clone().map(|page| Page { all: true, ..page });
            cx.notify();
        }
    }

    pub fn edits_loaded(&mut self, id: &MessageId, revisions: &[Revision], cx: &mut Context<Self>) {
        let clock_24h = cx.global::<Settings>().clock_24h;
        for position in 0..self.histories.len() {
            let spot = &self.histories[position].spot;
            if spot.message() != id {
                continue;
            }
            let Some(Row::Message(row)) = self.row_of(spot).and_then(|index| self.row_at(index))
            else {
                continue;
            };
            let page = Page::new(revisions, row, &self.zone, clock_24h);
            let history = &mut self.histories[position];
            history.next = Some(Page {
                all: history.shown.as_ref().is_some_and(|shown| shown.all),
                ..page
            });
        }
        cx.notify();
    }

    pub fn edits_failed(&mut self, id: &MessageId, cx: &mut Context<Self>) {
        self.histories
            .retain(|history| history.spot.message() != id || history.shown.is_some());
        cx.notify();
    }

    fn edits_measured(&mut self, spot: &Spot, height: Pixels, cx: &mut Context<Self>) {
        let Some(history) = self.history(spot) else {
            return;
        };
        let Some(page) = history.next.take() else {
            return;
        };
        history.shown = Some(page);
        let by = height - history.height.replace(height);
        self.grow_row(spot, by);
        cx.notify();
    }

    pub fn edits_follow_rows(&mut self, in_thread: bool) {
        let mut histories = std::mem::take(&mut self.histories);
        histories.retain_mut(|history| {
            if history.spot.in_thread() != in_thread {
                return true;
            }
            let Some(Row::Message(row)) = self
                .row_of(&history.spot)
                .and_then(|index| self.row_at(index))
            else {
                return false;
            };
            if row.edited && row.plain != history.text {
                history.text = row.plain.clone();
                self.client
                    .message(MessageCommand::LoadEdits(row.id.clone()));
            }
            row.edited
        });
        self.histories = histories;
    }

    fn history(&mut self, spot: &Spot) -> Option<&mut History> {
        self.histories
            .iter_mut()
            .find(|history| &history.spot == spot)
    }

    fn row_of(&self, spot: &Spot) -> Option<usize> {
        if spot.in_thread() {
            return self.thread_row_index(spot.message());
        }
        self.rows
            .iter()
            .position(|row| matches!(row, Row::Message(row) if &row.id == spot.message()))
    }

    fn grow_row(&self, spot: &Spot, by: Pixels) {
        let Some(index) = self.row_of(spot) else {
            return;
        };
        match (index.checked_sub(THREAD_ROWS), &self.thread) {
            (Some(index), Some(thread)) => grow_upward(&thread.list_state, index, by),
            (Some(_), None) => {}
            (None, _) => grow_upward(&self.list_state, index, by),
        }
    }
}
