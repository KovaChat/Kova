mod leaf;

use std::{cell::Cell, ops::Range};

use gpui::{
    AnyElement, ClipboardItem, Context, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString,
    TextLayout, prelude::*,
};
use kova_core::MessageId;

use crate::input::word_at;

use super::{
    ChatView, embed,
    thread::THREAD_ROWS,
    timeline::{MessageRow, Row},
};
use leaf::{Leaves, Tracked};

const WORD_CLICKS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    row: usize,
    leaf: usize,
    offset: usize,
}

struct End {
    message: MessageId,
    place: Place,
}

#[derive(Default)]
pub struct Selection {
    leaves: Leaves,
    ends: Option<[End; 2]>,
    dragging: bool,
}

pub struct Cursor<'a> {
    selection: &'a Selection,
    row: usize,
    next: Cell<usize>,
}

fn in_thread(row: usize) -> bool {
    row >= THREAD_ROWS
}

impl Selection {
    pub fn cursor(&self, row: usize) -> Cursor<'_> {
        Cursor {
            selection: self,
            row,
            next: Cell::new(0),
        }
    }

    fn places(&self) -> Option<[Place; 2]> {
        let [anchor, head] = self.ends.as_ref()?;
        let (anchor, head) = (anchor.place, head.place);
        (anchor != head).then(|| [anchor.min(head), anchor.max(head)])
    }

    pub fn is_set(&self) -> bool {
        self.places().is_some()
    }

    pub fn covers(&self, row: usize) -> bool {
        self.places()
            .is_some_and(|[start, end]| (start.row..=end.row).contains(&row))
    }
}

impl Cursor<'_> {
    pub fn skip(&self) {
        self.next.set(self.next.get() + 1);
    }

    pub fn track(
        &self,
        text: &SharedString,
        layout: Option<TextLayout>,
        child: impl IntoElement,
    ) -> AnyElement {
        let index = self.next.get();
        self.skip();
        let selected = self
            .selection
            .places()
            .and_then(|places| part(places, self.row, index, text));
        Tracked {
            child: child.into_any_element(),
            row: self.row,
            index,
            text: text.clone(),
            layout,
            selected,
            leaves: self.selection.leaves.clone(),
        }
        .into_any_element()
    }
}

fn part([start, end]: [Place; 2], row: usize, leaf: usize, text: &str) -> Option<Range<usize>> {
    let here = (row, leaf);
    if here < (start.row, start.leaf) || here > (end.row, end.leaf) {
        return None;
    }
    let from = if here == (start.row, start.leaf) {
        boundary(text, start.offset)
    } else {
        0
    };
    let to = if here == (end.row, end.leaf) {
        boundary(text, end.offset)
    } else {
        text.len()
    };
    (from < to).then_some(from..to)
}

fn boundary(text: &str, offset: usize) -> usize {
    (0..=offset.min(text.len()))
        .rev()
        .find(|offset| text.is_char_boundary(*offset))
        .unwrap_or_default()
}

fn selected_in_row(places: [Place; 2], row: usize, message: &MessageRow) -> Option<String> {
    let mut copied: Option<String> = None;
    for (leaf, (before, text)) in message.rich()?.leaves().into_iter().enumerate() {
        if let Some(range) = part(places, row, leaf, &text) {
            let copied = match &mut copied {
                Some(copied) => {
                    copied.push_str(&before);
                    copied
                }
                None => copied.insert(String::new()),
            };
            copied.push_str(&text[range]);
        }
    }
    copied
}

impl ChatView {
    pub fn selection_follows_rows(&mut self) {
        self.selection.leaves.borrow_mut().clear();
        let Some(mut ends) = self.selection.ends.take() else {
            return;
        };
        for end in &mut ends {
            let is_there = matches!(
                self.row_at(end.place.row),
                Some(Row::Message(row)) if row.id == end.message
            );
            if is_there {
                continue;
            }
            let found = if in_thread(end.place.row) {
                self.thread_row_index(&end.message)
            } else {
                self.rows
                    .iter()
                    .position(|row| matches!(row, Row::Message(row) if row.id == end.message))
            };
            let Some(row) = found else {
                self.selection.dragging = false;
                return;
            };
            end.place.row = row;
        }
        self.selection.ends = Some(ends);
    }

    fn select_between(&mut self, anchor: Place, head: Place) {
        let end = |place: Place| match self.row_at(place.row) {
            Some(Row::Message(row)) => Some(End {
                message: row.id.clone(),
                place,
            }),
            _ => None,
        };
        self.selection.ends = end(anchor)
            .zip(end(head))
            .map(|(anchor, head)| [anchor, head]);
    }

    pub fn start_selection(&mut self, row: usize, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let had_selection = self.selection.is_set();
        self.selection.ends = None;
        let clicked = leaf::beside(
            &self.selection.leaves.borrow(),
            event.position,
            in_thread(row),
        )
        .map(|(leaf, place)| {
            let [anchor, head] = match event.click_count {
                ..WORD_CLICKS => [place, place],
                WORD_CLICKS => {
                    let word = word_at(&leaf.text, place.offset);
                    [leaf.place(word.start), leaf.place(word.end)]
                }
                _ => [
                    Place {
                        leaf: 0,
                        offset: 0,
                        ..place
                    },
                    Place {
                        leaf: usize::MAX,
                        ..place
                    },
                ],
            };
            (anchor, head)
        });
        if let Some((anchor, head)) = clicked {
            self.selection.dragging = event.click_count < WORD_CLICKS;
            self.select_between(anchor, head);
        }
        if had_selection || self.selection.is_set() {
            cx.notify();
        }
    }

    pub fn drag_selection(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.selection.dragging {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.selection.dragging = false;
            return;
        }
        let Some([anchor, head]) = &self.selection.ends else {
            return;
        };
        let (anchor, before) = (anchor.place, head.place);
        let head = leaf::nearest(
            &self.selection.leaves.borrow(),
            event.position,
            in_thread(anchor.row),
        );
        if let Some(head) = head.filter(|head| *head != before) {
            self.select_between(anchor, head);
            cx.notify();
        }
    }

    #[cfg_attr(not(target_os = "linux"), expect(unused_variables))]
    pub fn finish_selection(&mut self, cx: &mut Context<Self>) {
        self.selection.dragging = false;
        #[cfg(target_os = "linux")]
        if let Some(text) = self.selected_text(cx) {
            cx.write_to_primary(ClipboardItem::new_string(text));
        }
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let was_set = self.selection.is_set();
        self.selection.ends = None;
        if was_set {
            cx.notify();
        }
        was_set
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub fn selected_text(&self, cx: &Context<Self>) -> Option<String> {
        let places = self.selection.places()?;
        let parts: Vec<String> = (places[0].row..=places[1].row)
            .filter_map(|index| match self.row_at(index)? {
                Row::Message(row)
                    if self.hidden_reason(row, cx).is_none() && !embed::hides_text(self, row) =>
                {
                    selected_in_row(places, index, row)
                }
                _ => None,
            })
            .collect();
        (!parts.is_empty()).then(|| parts.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(row: usize, leaf: usize, offset: usize) -> Place {
        Place { row, leaf, offset }
    }

    #[test]
    fn a_selection_takes_the_ends_in_part_and_everything_between_whole() {
        let places = [place(1, 1, 3), place(3, 0, 2)];
        assert_eq!(part(places, 1, 0, "before"), None);
        assert_eq!(part(places, 1, 1, "hello"), Some(3..5));
        assert_eq!(part(places, 2, 4, "whole"), Some(0..5));
        assert_eq!(part(places, 3, 0, "end"), Some(0..2));
        assert_eq!(part(places, 3, 1, "after"), None);
    }

    #[test]
    fn an_edit_that_shortens_the_text_cuts_no_letter_in_half() {
        let places = [place(0, 0, 1), place(0, 0, 99)];
        assert_eq!(part(places, 0, 0, "\u{e9}a"), Some(0..3));
        assert_eq!(part([place(0, 0, 9), place(0, 0, 12)], 0, 0, "ab"), None);
    }
}
