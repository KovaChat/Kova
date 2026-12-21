mod actions;
mod album;
mod cards;
mod content;
mod focus;
mod folds;
mod growing;
mod history;
mod jump;
mod marks;
mod message;
mod notes;
mod notice;
mod notice_runs;
mod pinned;
mod poll;
mod receipts;
mod rich;
mod row;

use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};
use kova_core::{NicknameMap, TimelineItem};

use crate::theme;

use super::{ChatView, thread::THREAD_ROWS};
use notice::NoticeRow;

pub use album::{head as album_head, heads as album_heads};
pub use cards::{Above, Cards, above};
pub use focus::Focus;
pub use growing::{Growing, extend_tail, render as render_grown, sent_now};
pub use history::History;
pub use marks::{Marks, autoscroll_mark, extend_dirty, overlay};
pub use message::{GROUP, Start, side_time};
pub use pinned::{Pins, preview};
pub use receipts::Receipts;
pub use row::{Content, MessageRow, audio_info, video_info};

const GROUP_WINDOW_MS: u64 = 5 * 60 * 1000;
const TIME_FORMAT_24: &str = "%H:%M";
const TIME_FORMAT_12: &str = "%-I:%M %p";
const DATE_FORMAT: &str = "%-d %B";
const DATE_FORMAT_YEAR: &str = "%-d %B %Y";
const ROW_PADDING_X: f32 = 20.0;
const DIVIDER_TOP: f32 = 20.0;
const DIVIDER_BOTTOM: f32 = 2.0;

pub enum Row {
    DayDivider {
        timestamp_ms: u64,
        label: SharedString,
    },
    Message(Box<MessageRow>),
    Notice(Box<NoticeRow>),
    Hidden,
}

impl Row {
    pub fn new(
        item: TimelineItem,
        zone: &TimeZone,
        clock_24h: bool,
        nicknames: &NicknameMap,
    ) -> Self {
        match item {
            TimelineItem::DayDivider { timestamp_ms } => Self::DayDivider {
                timestamp_ms,
                label: day_label(
                    timestamp_ms,
                    &Timestamp::now().to_zoned_datetime(zone.clone()),
                ),
            },
            TimelineItem::Message(message) => Self::Message(Box::new(MessageRow::new(
                *message, zone, clock_24h, nicknames,
            ))),
            TimelineItem::Notice(notice) => Self::Notice(Box::new(NoticeRow::new(
                *notice, zone, clock_24h, nicknames,
            ))),
            TimelineItem::Hidden => Self::Hidden,
        }
    }
}

pub fn render_row(view: &ChatView, index: usize, cx: &mut Context<ChatView>) -> AnyElement {
    let unread = view.marks.unread_index(view.reached_start) == Some(index);
    let row = match &view.rows[index] {
        Row::DayDivider { label, .. } => render_divider(label.clone()),
        Row::Message(row) => {
            let start = above(&view.rows, index, view.cards(cx).as_ref()).start(
                &row.sender_id,
                row.timestamp_ms,
                unread || row.reply.is_some(),
            );
            message::render(view, row, index, start, cx)
        }
        Row::Notice(row) => notice::render(row, index, cx),
        Row::Hidden => div().into_any_element(),
    };
    let transfers = view.transfers_after(index, cx);
    if !unread && transfers.is_empty() {
        return row;
    }
    div()
        .flex()
        .flex_col()
        .w_full()
        .children(unread.then(|| marks::render_divider(view, cx)))
        .child(row)
        .children(transfers)
        .into_any_element()
}

pub fn render_thread_row(
    rows: &[Row],
    view: &ChatView,
    index: usize,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    match &rows[index] {
        Row::DayDivider { label, .. } => render_divider(label.clone()),
        Row::Message(row) => {
            let after_root =
                previous_message(rows, index).is_some_and(|previous| previous.thread.is_some());
            let start = above(rows, index, None).start(
                &row.sender_id,
                row.timestamp_ms,
                after_root || row.reply.is_some(),
            );
            message::render(view, row, THREAD_ROWS + index, start, cx)
        }
        Row::Notice(_) | Row::Hidden => div().into_any_element(),
    }
}

fn render_divider(date: SharedString) -> AnyElement {
    div()
        .w_full()
        .px(px(ROW_PADDING_X))
        .pt(px(DIVIDER_TOP))
        .pb(px(DIVIDER_BOTTOM))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(date)
        .into_any_element()
}

pub fn day_label(timestamp_ms: u64, now: &ZonedDateTime) -> SharedString {
    let Some(day) = i64::try_from(timestamp_ms)
        .ok()
        .and_then(|millisecond| Timestamp::from_millisecond(millisecond).ok())
        .map(|timestamp| timestamp.to_zoned_datetime(now.time_zone().clone()))
    else {
        return SharedString::default();
    };
    if day.date() == now.date() {
        "Today".into()
    } else if now
        .date()
        .yesterday()
        .is_ok_and(|yesterday| day.date() == yesterday)
    {
        "Yesterday".into()
    } else if day.year() == now.year() {
        day.strftime(DATE_FORMAT).to_string().into()
    } else {
        day.strftime(DATE_FORMAT_YEAR).to_string().into()
    }
}

pub fn sent_at(row: &Row) -> Option<u64> {
    match row {
        Row::Message(message) => Some(message.timestamp_ms),
        Row::Notice(notice) => Some(notice.timestamp_ms()),
        Row::DayDivider { .. } | Row::Hidden => None,
    }
}

pub fn time_label(timestamp_ms: u64, zone: &TimeZone, clock_24h: bool) -> SharedString {
    format_time(timestamp_ms, time_format(clock_24h), zone)
}

pub fn refresh_days(rows: &mut [Row], zone: &TimeZone) {
    let now = Timestamp::now().to_zoned_datetime(zone.clone());
    for row in rows {
        if let Row::DayDivider {
            timestamp_ms,
            label,
        } = row
        {
            *label = day_label(*timestamp_ms, &now);
        }
    }
}

pub fn last_own_message(rows: &[Row]) -> Option<&MessageRow> {
    rows.iter().rev().find_map(|row| match row {
        Row::Message(message) if message.editable && !message.plain.is_empty() => Some(&**message),
        _ => None,
    })
}

fn previous_message(rows: &[Row], index: usize) -> Option<&MessageRow> {
    for row in rows[..index].iter().rev() {
        match row {
            Row::Message(message) => return Some(&**message),
            Row::DayDivider { .. } | Row::Notice(_) => return None,
            Row::Hidden => {}
        }
    }
    None
}

fn starts_group(
    previous: Option<(&str, u64)>,
    sender_id: &str,
    timestamp_ms: u64,
    is_reply: bool,
) -> bool {
    is_reply
        || previous.is_none_or(|(previous_sender, previous_ms)| {
            previous_sender != sender_id
                || timestamp_ms.saturating_sub(previous_ms) > GROUP_WINDOW_MS
        })
}

pub fn refresh_role_names(
    rows: &mut [Row],
    nicknames: &NicknameMap,
    member: &dyn Fn(&str) -> Option<Arc<str>>,
) -> bool {
    let mut changed = false;
    for row in rows {
        if let Row::Notice(notice) = row
            && notice.names_roles()
        {
            changed |= notice.refresh_names(nicknames, member);
        }
    }
    changed
}

pub fn refresh_nicknames(rows: &mut [Row], nicknames: &NicknameMap) -> bool {
    let mut changed = false;
    for row in rows {
        if let Row::Notice(notice) = row {
            changed |= notice.refresh_names(nicknames, &|_| None);
        }
        if let Row::Message(message) = row {
            if let Content::Rich(text) = &mut message.content {
                changed |= text.refresh_mentions(nicknames);
            }
            if let Some(caption) = &mut message.caption {
                changed |= caption.refresh_mentions(nicknames);
            }
        }
    }
    changed
}

pub fn refresh_times(rows: &mut [Row], zone: &TimeZone, clock_24h: bool) {
    for row in rows {
        match row {
            Row::Message(message) => {
                message.time = format_time(message.timestamp_ms, time_format(clock_24h), zone);
            }
            Row::Notice(notice) => notice.refresh_time(zone, clock_24h),
            _ => {}
        }
    }
}

fn time_format(clock_24h: bool) -> &'static str {
    if clock_24h {
        TIME_FORMAT_24
    } else {
        TIME_FORMAT_12
    }
}

pub fn format_time(timestamp_ms: u64, format: &str, zone: &TimeZone) -> SharedString {
    i64::try_from(timestamp_ms)
        .ok()
        .and_then(|millisecond| Timestamp::from_millisecond(millisecond).ok())
        .map(|timestamp| {
            timestamp
                .to_zoned_datetime(zone.clone())
                .strftime(format)
                .to_string()
        })
        .unwrap_or_default()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_labels_name_recent_days_and_add_old_years() {
        let now: ZonedDateTime = "2026-12-13T10:00:00[UTC]".parse().unwrap();
        let label = |date: &str| {
            let day: ZonedDateTime = format!("{date}T23:00:00[UTC]").parse().unwrap();
            day_label(day.timestamp().as_millisecond() as u64, &now)
        };
        assert_eq!(label("2026-12-13").as_ref(), "Today");
        assert_eq!(label("2026-12-12").as_ref(), "Yesterday");
        assert_eq!(label("2026-12-11").as_ref(), "11 December");
        assert_eq!(label("2025-12-11").as_ref(), "11 December 2025");
    }

    #[test]
    fn messages_group_by_sender_within_five_minutes_unless_replying() {
        let previous = Some(("@alice:localhost", 1_000));
        assert!(!starts_group(previous, "@alice:localhost", 61_000, false));
        assert!(starts_group(previous, "@bob:localhost", 61_000, false));
        assert!(starts_group(
            previous,
            "@alice:localhost",
            1_000 + GROUP_WINDOW_MS + 1,
            false
        ));
        assert!(starts_group(previous, "@alice:localhost", 2_000, true));
        assert!(starts_group(None, "@alice:localhost", 2_000, false));
    }
}
