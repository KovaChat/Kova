use std::ops::Range;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ListScrollEvent, anchored, canvas, deferred, div,
    linear_color_stop, linear_gradient, point, prelude::*, rgb,
};

use crate::{
    chat::ChatView,
    icons::{self, Icon},
    theme,
};

use super::{
    DIVIDER_TOP, ROW_PADDING_X, Row,
    jump::{Arrival, Highlight, Jump},
    notice_runs,
};

const SCROLL_MARK: f32 = 32.0;
const SCROLL_MARK_ICON: f32 = 12.0;
const FADE_HEIGHT: f32 = 20.0;
const BAR_HEIGHT: f32 = 28.0;
const BAR_GAP: f32 = 6.0;
const UNREAD_LABEL: &str = "New messages";
const SINCE: &str = "since";

#[derive(Default)]
pub struct Marks {
    unread: Option<Unread>,
    pub(super) jump: Option<Jump>,
    pub(super) arrival: Option<Arrival>,
    pub(super) highlight: Option<Highlight>,
    pub(super) scrolled_up: bool,
}

struct Unread {
    read_until_ms: u64,
    index: Option<usize>,
    scanned: usize,
    older: bool,
    seen: bool,
}

impl Marks {
    pub fn is_scrolled_up(&self) -> bool {
        self.scrolled_up
    }

    pub fn unread_index(&self, reached_start: bool) -> Option<usize> {
        let unread = self.unread.as_ref()?;
        if unread.older || reached_start {
            unread.index
        } else {
            None
        }
    }
}

impl Unread {
    fn update(&mut self, rows: &[Row], from: usize) -> bool {
        let settled = match self.index {
            Some(index) => index < from,
            None => self.scanned > 0 && from >= self.scanned,
        };
        if settled {
            return false;
        }
        let previous = self.index;
        let messages = rows.iter().map(|row| match row {
            Row::Message(message) => Some((message.own, message.timestamp_ms)),
            _ => None,
        });
        (self.index, self.older) = first_unread(messages, self.read_until_ms);
        self.scanned = rows.len();
        previous != self.index
    }
}

fn first_unread(
    messages: impl Iterator<Item = Option<(bool, u64)>>,
    read_until_ms: u64,
) -> (Option<usize>, bool) {
    let (mut first, mut older) = (None, false);
    for (index, (own, timestamp_ms)) in messages
        .enumerate()
        .filter_map(|(index, message)| Some((index, message?)))
    {
        if own || timestamp_ms <= read_until_ms {
            older = true;
            first = None;
        } else if first.is_none() {
            first = Some(index);
        }
    }
    (first, older)
}

pub fn extend_dirty(
    dirty: Option<Range<usize>>,
    replaced: Range<usize>,
    count: usize,
) -> Range<usize> {
    let added = replaced.start..replaced.start + count;
    let Some(dirty) = dirty else {
        return added;
    };
    let end = if dirty.end <= replaced.start {
        dirty.end
    } else if dirty.end >= replaced.end {
        dirty.end + count - replaced.len()
    } else {
        added.end
    };
    dirty.start.min(added.start)..end.max(added.end)
}

impl ChatView {
    pub fn timeline_changed(&mut self, dirty: Range<usize>, cx: &mut Context<Self>) {
        if let Some(changed) = notice_runs::collapse(&mut self.rows, dirty.clone()) {
            self.list_state.remeasure_items(changed);
        }
        if let Some(unread) = &mut self.marks.unread {
            let previous = unread.index;
            if unread.update(&self.rows, dirty.start) {
                self.remeasure_divider(previous);
            }
        }
        self.finish_jump(cx);
    }

    pub fn unread_start(&mut self, room_id: &str, read_until_ms: u64) {
        if !self.is_open(room_id) {
            return;
        }
        let mut unread = Unread {
            read_until_ms,
            index: None,
            scanned: 0,
            older: false,
            seen: false,
        };
        unread.update(&self.rows, 0);
        self.marks.unread = Some(unread);
        self.remeasure_divider(None);
    }

    fn remeasure_divider(&self, previous: Option<usize>) {
        let count = self.rows.len();
        let current = self.marks.unread.as_ref().and_then(|unread| unread.index);
        for index in [previous, current]
            .into_iter()
            .flatten()
            .filter(|index| *index < count)
        {
            self.list_state.remeasure_items(index..index + 1);
        }
    }

    pub fn toggle_run(&mut self, head: usize, cx: &mut Context<Self>) {
        let range = notice_runs::toggle(&mut self.rows, head);
        self.list_state.remeasure_items(range);
        cx.notify();
    }

    pub fn list_scrolled(&mut self, event: &ListScrollEvent) {
        self.marks.scrolled_up = event.is_scrolled;
        self.marks.arrival = None;
        self.load_newer_near(event.visible_range.end);
        self.send_reading();
    }

    fn mark_unread_seen(&mut self, cx: &mut Context<Self>) {
        if let Some(unread) = &mut self.marks.unread
            && !unread.seen
        {
            unread.seen = true;
            cx.notify();
        }
    }

    fn shows_unread_bar(&self) -> bool {
        self.marks.unread.as_ref().is_some_and(|unread| {
            !unread.seen
                && match self.marks.unread_index(self.reached_start) {
                    Some(index) => self.list_state.item_is_above_viewport(index) == Some(true),
                    None => unread.index.is_some(),
                }
        })
    }
}

pub fn render_divider(view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
    let seen = view.marks.unread.as_ref().is_none_or(|unread| unread.seen);
    let probe = (!seen).then(|| {
        let entity = cx.entity().downgrade();
        canvas(
            move |bounds, window, cx| {
                if bounds.intersects(&window.content_mask().bounds) {
                    cx.defer(move |cx| {
                        let _ = entity.update(cx, |view, cx| view.mark_unread_seen(cx));
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    });
    div()
        .relative()
        .w_full()
        .px(px(ROW_PADDING_X))
        .pt(px(DIVIDER_TOP))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_BRIGHT))
        .child(UNREAD_LABEL)
        .children(probe)
        .into_any_element()
}

pub fn overlay(
    view: &ChatView,
    timeline: impl IntoElement,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let unread_bar = view.shows_unread_bar().then(|| {
        let since = view
            .marks
            .unread_index(view.reached_start)
            .and_then(|index| match &view.rows[index] {
                Row::Message(message) => Some(message.time.clone()),
                _ => None,
            });
        let label = div()
            .flex()
            .gap(px(BAR_GAP))
            .child(UNREAD_LABEL)
            .children(since.map(|time| div().child(SINCE).child(time).flex().gap(px(BAR_GAP))));
        bar(
            "jump-unread",
            label,
            "Jump to first unread",
            icons::ARROW_UP,
        )
        .top_0()
        .bg(rgb(theme::SELECTED))
        .text_color(rgb(theme::TEXT_BRIGHT))
        .on_click(cx.listener(|this, _, _, cx| this.jump_to_unread(cx)))
    });
    let present_bar = (view.marks.scrolled_up || view.focus.is_set()).then(|| {
        bar(
            "jump-present",
            div().child("You're viewing older messages"),
            "Jump to present",
            icons::ARROW_DOWN,
        )
        .bottom_0()
        .when(view.focus.is_set(), |this| this.relative().flex_none())
        .bg(rgb(theme::FIELD))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .on_click(cx.listener(|this, _, _, cx| this.jump_to_present(cx)))
    });
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .children(view.arrival_probe(cx))
        .child(timeline)
        .child(view.autoscroll.listen())
        .child(top_fade())
        .children(unread_bar)
        .children(present_bar)
        .into_any_element()
}

pub fn autoscroll_mark(view: &ChatView) -> Option<AnyElement> {
    let center = view.autoscroll.anchor()?;
    let corner = center - point(px(SCROLL_MARK / 2.0), px(SCROLL_MARK / 2.0));
    Some(
        deferred(
            anchored().position(corner).child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .size(px(SCROLL_MARK))
                    .rounded_full()
                    .bg(rgb(theme::FIELD))
                    .border_1()
                    .border_color(rgb(theme::POPOVER_LINE))
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(icons::CHEVRON_UP.size(SCROLL_MARK_ICON))
                    .child(icons::CHEVRON_DOWN.size(SCROLL_MARK_ICON)),
            ),
        )
        .into_any_element(),
    )
}

fn top_fade() -> impl IntoElement {
    let background = rgb(theme::BACKGROUND);
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(FADE_HEIGHT))
        .bg(linear_gradient(
            180.0,
            linear_color_stop(background, 0.0),
            linear_color_stop(background.alpha(0.0), 1.0),
        ))
}

fn bar(
    id: &'static str,
    label: impl IntoElement,
    action: &'static str,
    icon: Icon,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .occlude()
        .absolute()
        .left_0()
        .right_0()
        .h(px(BAR_HEIGHT))
        .flex()
        .items_center()
        .justify_between()
        .px(px(ROW_PADDING_X))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .cursor_pointer()
        .child(div().min_w_0().overflow_hidden().child(label))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(BAR_GAP))
                .child(action)
                .child(icon),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_unread_follows_the_read_point_and_own_messages() {
        let read = |messages: &[Option<(bool, u64)>]| first_unread(messages.iter().copied(), 10);
        assert_eq!(
            read(&[Some((false, 5)), None, Some((false, 11)), Some((false, 12))]),
            (Some(2), true)
        );
        assert_eq!(
            read(&[Some((false, 11)), Some((true, 12)), Some((false, 13))]),
            (Some(2), true)
        );
        assert_eq!(read(&[Some((false, 11))]), (Some(0), false));
        assert_eq!(read(&[Some((false, 11)), Some((true, 12))]), (None, true));
    }

    #[test]
    fn dirty_ranges_follow_later_splices() {
        assert_eq!(extend_dirty(None, 3..3, 2), 3..5);
        assert_eq!(extend_dirty(Some(10..12), 0..0, 5), 0..17);
        assert_eq!(extend_dirty(Some(0..5), 20..20, 1), 0..21);
        assert_eq!(extend_dirty(Some(4..8), 6..10, 1), 4..7);
        assert_eq!(extend_dirty(Some(4..6), 2..5, 0), 2..3);
    }
}
