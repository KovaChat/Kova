use std::ops::Range;

use gpui::{AnyElement, App, AvailableSpace, Context, Pixels, Window, div, prelude::*, size};
use kova_core::SendState;

use crate::{
    chat::ChatView,
    motion::{Glide, MESSAGE_SENT},
};

use super::Row;

#[derive(Default)]
pub struct Growing {
    rows: Vec<(usize, Glide)>,
    removed: Option<Glide>,
    width: Pixels,
}

impl Growing {
    pub fn splice(&mut self, replaced: &Range<usize>, count: usize) {
        let removed = &mut self.removed;
        self.rows.retain_mut(|(index, glide)| {
            let moved = follow(*index, replaced, count);
            match moved {
                Some(moved) => *index = moved,
                None => *removed = Some(*glide),
            }
            moved.is_some()
        });
        if count > replaced.len()
            && let Some(glide) = removed.take()
        {
            self.rows.push((replaced.start + count - 1, glide));
        }
    }

    pub fn start(&mut self, rows: Range<usize>, width: Pixels, cx: &App) {
        self.width = width;
        let glide = Glide::new(0.0, 1.0, MESSAGE_SENT, cx);
        self.rows.extend(rows.map(|index| (index, glide)));
    }

    pub fn advance(&mut self) -> bool {
        self.rows.retain(|(_, glide)| glide.is_moving());
        self.removed = self.removed.filter(Glide::is_moving);
        !self.rows.is_empty()
    }

    fn share(&self, index: usize) -> Option<f32> {
        self.rows
            .iter()
            .find(|(growing, _)| *growing == index)
            .map(|(_, glide)| glide.value())
    }
}

pub fn follow(index: usize, replaced: &Range<usize>, count: usize) -> Option<usize> {
    if index < replaced.start {
        Some(index)
    } else if index >= replaced.end {
        Some(index + count - replaced.len())
    } else {
        (count == replaced.len()).then_some(index)
    }
}

pub fn extend_tail(
    tail: Option<Range<usize>>,
    replaced: &Range<usize>,
    count: usize,
    rows: usize,
) -> Option<Range<usize>> {
    if replaced.is_empty() && replaced.start + count == rows {
        let start = tail.map_or(replaced.start, |tail| tail.start);
        return Some(start..rows);
    }
    let start = follow(tail?.start, replaced, count)?;
    (start < rows).then_some(start..rows)
}

pub fn sent_now(rows: &[Row], added: Range<usize>) -> bool {
    added.start > 0
        && added.end == rows.len()
        && rows[added].iter().any(
            |row| matches!(row, Row::Message(message) if message.own && message.state == SendState::Sending),
        )
}

pub fn render(
    growing: &Growing,
    index: usize,
    window: &mut Window,
    cx: &mut Context<ChatView>,
    row: impl Fn(&mut Context<ChatView>) -> AnyElement,
) -> AnyElement {
    let Some(share) = growing.share(index) else {
        return row(cx);
    };
    let width = AvailableSpace::Definite(growing.width);
    let natural = row(cx).layout_as_root(size(width, AvailableSpace::MinContent), window, cx);
    div()
        .w_full()
        .h(natural.height * share)
        .overflow_hidden()
        .child(row(cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_keeps_growing_while_the_rows_around_it_change() {
        assert_eq!(follow(5, &(5..6), 1), Some(5));
        assert_eq!(follow(5, &(0..0), 3), Some(8));
        assert_eq!(follow(5, &(2..4), 0), Some(3));
        assert_eq!(follow(5, &(6..6), 1), Some(5));
        assert_eq!(follow(5, &(5..6), 0), None);
    }

    #[test]
    fn a_sent_message_keeps_growing_when_its_echo_is_replaced() {
        let mut growing = Growing {
            rows: vec![(4, Glide::resting(0.5))],
            ..Growing::default()
        };
        growing.splice(&(4..5), 0);
        assert_eq!(growing.share(4), None);
        growing.splice(&(4..4), 1);
        assert_eq!(growing.share(4), Some(0.5));
    }

    #[test]
    fn rows_added_at_the_end_count_as_one_tail() {
        let tail = extend_tail(None, &(9..9), 1, 10);
        assert_eq!(tail, Some(9..10));
        let tail = extend_tail(tail, &(10..10), 1, 11);
        assert_eq!(tail, Some(9..11));
        assert_eq!(extend_tail(tail.clone(), &(0..0), 4, 15), Some(13..15));
        assert_eq!(extend_tail(tail, &(9..10), 0, 10), None);
        assert_eq!(extend_tail(None, &(3..4), 1, 10), None);
    }
}
