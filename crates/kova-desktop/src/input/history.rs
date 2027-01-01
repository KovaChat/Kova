use kova_platform::clock::Instant;
use std::{collections::VecDeque, ops::Range, time::Duration};

use gpui::SharedString;

const MAX_STEPS: usize = 200;
const MAX_BYTES: usize = 4 * 1024 * 1024;
const PAUSE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Change {
    Typing,
    Erasing,
    Single,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Snapshot {
    pub content: SharedString,
    pub selected_range: Range<usize>,
    pub selection_reversed: bool,
}

#[derive(Default)]
pub(super) struct History {
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    group: Option<(Change, Instant)>,
}

impl History {
    pub fn record(&mut self, before: Snapshot, change: Change, text: &str, now: Instant) {
        let typed = &before.content[..before.selected_range.start];
        let starts_word = typed.ends_with(char::is_whitespace)
            && text.starts_with(|first: char| !first.is_whitespace());
        let continues = change != Change::Single
            && before.selected_range.is_empty()
            && !(change == Change::Typing && starts_word)
            && self
                .group
                .is_some_and(|(previous, at)| previous == change && now.duration_since(at) < PAUSE);
        self.group = Some((change, now));
        self.redo.clear();
        if continues {
            return;
        }
        self.undo.push_back(before);
        let mut bytes: usize = self.undo.iter().map(|step| step.content.len()).sum();
        while self.undo.len() > 1 && (self.undo.len() > MAX_STEPS || bytes > MAX_BYTES) {
            bytes -= self
                .undo
                .pop_front()
                .map_or(0, |oldest| oldest.content.len());
        }
    }

    pub fn keep_group(&mut self, now: Instant) {
        if let Some((_, at)) = &mut self.group {
            *at = now;
        }
    }

    pub fn end_group(&mut self) {
        self.group = None;
    }

    pub fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        self.group = None;
        while let Some(step) = self.undo.pop_back() {
            if step.content != current.content {
                self.redo.push(current);
                return Some(step);
            }
        }
        None
    }

    pub fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        self.group = None;
        let step = self.redo.pop()?;
        self.undo.push_back(current);
        Some(step)
    }

    pub fn is_empty(&self) -> bool {
        self.undo.is_empty() && self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(content: &str) -> Snapshot {
        Snapshot {
            content: content.to_owned().into(),
            selected_range: content.len()..content.len(),
            selection_reversed: false,
        }
    }

    fn write(history: &mut History, content: &mut String, text: &str, now: Instant) {
        for character in text.chars() {
            let typed = character.to_string();
            history.record(at(content), Change::Typing, &typed, now);
            content.push(character);
        }
    }

    #[test]
    fn typing_is_undone_by_word_and_pause_and_a_new_edit_drops_redo() {
        let mut history = History::default();
        let mut content = String::new();
        let start = Instant::now();
        write(&mut history, &mut content, "one two", start);
        write(&mut history, &mut content, "x", start + PAUSE);
        assert_eq!(history.undo(at("one twox")), Some(at("one two")));
        assert_eq!(history.undo(at("one two")), Some(at("one ")));
        assert_eq!(history.redo(at("one ")), Some(at("one two")));
        assert_eq!(history.undo(at("one two")), Some(at("one ")));
        history.record(at("one "), Change::Single, "pasted", start + PAUSE);
        assert_eq!(history.redo(at("one pasted")), None);
        assert_eq!(history.undo(at("one pasted")), Some(at("one ")));
        assert_eq!(history.undo(at("one ")), Some(at("")));
        assert_eq!(history.undo(at("")), None);
    }

    #[test]
    fn steps_that_changed_nothing_are_skipped_and_old_ones_are_dropped() {
        let mut history = History::default();
        let now = Instant::now();
        history.record(at("a"), Change::Single, "b", now);
        history.record(at("ab"), Change::Single, "", now);
        assert_eq!(history.undo(at("ab")), Some(at("a")));
        let large = "x".repeat(MAX_BYTES / 2);
        for _ in 0..4 {
            history.record(at(&large), Change::Single, "y", now);
        }
        assert_eq!(history.undo.len(), 2);
    }
}
