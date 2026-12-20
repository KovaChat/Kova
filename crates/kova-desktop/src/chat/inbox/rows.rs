use std::{ops::Range, rc::Rc, sync::Arc};

use gpui::{HighlightStyle, SharedString};
use jiff::{ZonedDateTime, tz::TimeZone};
use kova_core::{InboxEntry, InboxReason};

use crate::{
    avatar::Avatar,
    chat::timeline::{day_label, format_time},
    theme,
};

const TIME_FORMAT_24: &str = "%H:%M";
const TIME_FORMAT_12: &str = "%-I:%M %p";

pub enum Row {
    Day(SharedString),
    Room(usize),
    Entry(usize),
}

#[derive(PartialEq)]
enum Key {
    Day(SharedString),
    Room(Arc<str>),
    Entry(Arc<str>, SharedString),
}

pub struct Splice {
    pub old: Range<usize>,
    pub new: usize,
}

pub struct Place {
    pub room_id: Arc<str>,
    pub name: SharedString,
    pub space: Option<SharedString>,
    pub avatar: Option<Avatar>,
    pub direct: bool,
}

pub struct Block {
    pub place: Rc<Place>,
    pub unread: bool,
}

pub struct Entry {
    pub block: usize,
    pub place: Rc<Place>,
    pub event_id: Arc<str>,
    pub thread_id: Option<Arc<str>>,
    pub sender_id: Arc<str>,
    pub sender_name: SharedString,
    pub sender_color: u32,
    pub avatar: Avatar,
    pub time: SharedString,
    pub text: SharedString,
    pub highlights: Vec<(Range<usize>, HighlightStyle)>,
    pub note: Option<SharedString>,
    pub unread: bool,
    timestamp_ms: u64,
}

impl Entry {
    pub fn new(
        found: InboxEntry,
        place: Place,
        highlights: Vec<(Range<usize>, HighlightStyle)>,
        zone: &TimeZone,
        clock_24h: bool,
    ) -> Self {
        let format = if clock_24h {
            TIME_FORMAT_24
        } else {
            TIME_FORMAT_12
        };
        let note = match found.reason {
            InboxReason::Mention if highlights.is_empty() => Some("Mentions you".into()),
            InboxReason::RoomMention => Some("Mentions everyone".into()),
            InboxReason::Keyword(keyword) => Some(format!("Keyword: {keyword}").into()),
            InboxReason::Reply => Some("Reply to you".into()),
            InboxReason::Mention | InboxReason::Direct | InboxReason::Message => None,
        };
        Self {
            block: 0,
            place: Rc::new(place),
            event_id: found.event_id,
            thread_id: found.thread_id,
            sender_color: theme::sender_color(&found.sender_id),
            avatar: Avatar::new(&found.sender_id, found.sender_avatar),
            sender_id: found.sender_id,
            sender_name: found.sender_name.into(),
            time: format_time(found.timestamp_ms, format, zone),
            text: found.text.into(),
            highlights,
            note,
            unread: !found.read,
            timestamp_ms: found.timestamp_ms,
        }
    }
}

#[derive(Default)]
pub struct Rows {
    pub list: Vec<Row>,
    pub blocks: Vec<Block>,
    entries: Vec<Entry>,
    keys: Vec<Key>,
}

impl Rows {
    pub fn append(&mut self, page: Vec<Entry>, now: &ZonedDateTime) -> Splice {
        self.entries.extend(page);
        self.arrange(now)
    }

    pub fn add(&mut self, entry: Entry, now: &ZonedDateTime) -> Splice {
        let place = self
            .entries
            .iter()
            .position(|known| known.timestamp_ms <= entry.timestamp_ms)
            .unwrap_or(self.entries.len());
        self.entries.insert(place, entry);
        self.arrange(now)
    }

    pub fn replace(&mut self, entry: Entry, now: &ZonedDateTime) -> Splice {
        let known = self
            .entries
            .iter_mut()
            .find(|known| known.event_id == entry.event_id);
        if let Some(known) = known {
            *known = entry;
        }
        self.arrange(now)
    }

    pub fn remove(&mut self, event_id: &str, now: &ZonedDateTime) -> Splice {
        self.entries.retain(|entry| *entry.event_id != *event_id);
        self.arrange(now)
    }

    fn arrange(&mut self, now: &ZonedDateTime) -> Splice {
        let before = std::mem::take(&mut self.keys);
        self.list.clear();
        self.blocks.clear();
        let mut today: Option<SharedString> = None;
        for (index, entry) in self.entries.iter_mut().enumerate() {
            let day = day_label(entry.timestamp_ms, now);
            let same_day = today.as_ref() == Some(&day);
            if !same_day {
                self.keys.push(Key::Day(day.clone()));
                self.list.push(Row::Day(day.clone()));
                today = Some(day);
            }
            let same_room = self
                .blocks
                .last()
                .is_some_and(|last| last.place.room_id == entry.place.room_id);
            if !same_day || !same_room {
                self.keys.push(Key::Room(entry.place.room_id.clone()));
                self.list.push(Row::Room(self.blocks.len()));
                self.blocks.push(Block {
                    place: entry.place.clone(),
                    unread: false,
                });
            }
            entry.block = self.blocks.len() - 1;
            self.blocks[entry.block].unread |= entry.unread;
            let key = Key::Entry(entry.event_id.clone(), entry.text.clone());
            self.keys.push(key);
            self.list.push(Row::Entry(index));
        }
        let same = |pair: &(&Key, &Key)| pair.0 == pair.1;
        let start = before.iter().zip(&self.keys).take_while(same).count();
        let (old, new) = (&before[start..], &self.keys[start..]);
        let end = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take_while(same)
            .count();
        Splice {
            old: start..before.len() - end,
            new: new.len() - end,
        }
    }

    pub fn entry(&self, index: usize) -> Option<&Entry> {
        match self.list.get(index)? {
            Row::Entry(entry) => self.entries.get(*entry),
            Row::Day(_) | Row::Room(_) => None,
        }
    }

    pub fn index_of(&self, event_id: &str) -> Option<usize> {
        (0..self.list.len()).find(|index| {
            self.entry(*index)
                .is_some_and(|entry| *entry.event_id == *event_id)
        })
    }

    pub fn mark_read(&mut self, room_ids: &[Arc<str>]) {
        for entry in &mut self.entries {
            if room_ids.contains(&entry.place.room_id) {
                entry.unread = false;
            }
        }
        for block in &mut self.blocks {
            if room_ids.contains(&block.place.room_id) {
                block.unread = false;
            }
        }
    }

    pub fn is_unread(&self, room_id: &Arc<str>) -> bool {
        self.blocks
            .iter()
            .any(|block| block.unread && block.place.room_id == *room_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> ZonedDateTime {
        "2026-12-16T12:00:00[UTC]".parse().unwrap()
    }

    fn entry(room: &str, time: &str) -> Entry {
        let sent: ZonedDateTime = format!("2026-12-{time}:00[UTC]").parse().unwrap();
        let place = Place {
            room_id: room.into(),
            name: room.to_owned().into(),
            space: None,
            avatar: None,
            direct: false,
        };
        let found = InboxEntry {
            room_id: room.into(),
            room_name: room.into(),
            event_id: time.into(),
            thread_id: None,
            sender_id: "@bob:x.org".into(),
            sender_name: "Bob".into(),
            sender_avatar: None,
            text: "Hi".into(),
            timestamp_ms: u64::try_from(sent.timestamp().as_millisecond()).unwrap(),
            reason: InboxReason::Message,
            read: false,
        };
        Entry::new(found, place, Vec::new(), &TimeZone::UTC, true)
    }

    fn shape(rows: &Rows) -> String {
        rows.list
            .iter()
            .map(|row| match row {
                Row::Day(_) => 'd',
                Row::Room(_) => 'r',
                Row::Entry(_) => 'e',
            })
            .collect()
    }

    fn page() -> Rows {
        let mut rows = Rows::default();
        let entries = [
            ("a", "16T11:00"),
            ("a", "16T10:00"),
            ("b", "16T09:00"),
            ("b", "15T22:00"),
            ("a", "15T21:00"),
        ];
        let entries = entries.map(|(room, time)| entry(room, time));
        rows.append(entries.into(), &now());
        rows
    }

    #[test]
    fn neighbors_of_one_room_share_a_block_until_the_day_changes() {
        let mut rows = page();
        assert_eq!(shape(&rows), "dreeredrere");
        rows.mark_read(&["a".into()]);
        let unread: Vec<bool> = rows.blocks.iter().map(|block| block.unread).collect();
        assert_eq!(unread, [false, true, true, false]);
    }

    #[test]
    fn a_change_only_touches_the_rows_around_it() {
        let mut rows = page();
        let splice = rows.add(entry("a", "16T11:30"), &now());
        assert_eq!((splice.old, splice.new), (2..2, 1));
        let splice = rows.add(entry("b", "16T11:45"), &now());
        assert_eq!((splice.old, splice.new), (1..1, 2));
        assert_eq!(shape(&rows), "drereeeredrere");
        assert_eq!(rows.index_of("16T11:30"), Some(4));
        let splice = rows.remove("16T09:00", &now());
        assert_eq!((splice.old, splice.new), (7..9, 0));
    }
}
