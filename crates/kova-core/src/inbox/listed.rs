use std::sync::Arc;

use super::InboxEntry;

#[derive(Default)]
pub(super) struct Listed {
    entries: Vec<InboxEntry>,
    pub more: bool,
}

#[derive(Clone, Debug)]
pub(super) enum ReadPart {
    Everything,
    Main,
    Thread(Arc<str>),
}

impl ReadPart {
    fn covers(&self, entry: &InboxEntry) -> bool {
        match self {
            Self::Everything => true,
            Self::Main => entry.thread_id.is_none(),
            Self::Thread(root) => entry.thread_id.as_ref() == Some(root),
        }
    }
}

impl Listed {
    pub fn append(&mut self, page: Vec<InboxEntry>) -> Vec<InboxEntry> {
        let new: Vec<InboxEntry> = page
            .into_iter()
            .filter(|entry| self.get(&entry.event_id).is_none())
            .collect();
        self.entries.extend(new.iter().cloned());
        new
    }

    pub fn get(&self, event_id: &str) -> Option<&InboxEntry> {
        self.entries
            .iter()
            .find(|entry| *entry.event_id == *event_id)
    }

    // The apps place a new entry by the same rule: above the first one that is not newer.
    pub fn add(&mut self, entry: &InboxEntry) -> bool {
        if self.get(&entry.event_id).is_some() {
            return false;
        }
        let place = self
            .entries
            .iter()
            .position(|known| known.timestamp_ms <= entry.timestamp_ms);
        if place.is_none() && self.more {
            return false;
        }
        self.entries
            .insert(place.unwrap_or(self.entries.len()), entry.clone());
        true
    }

    pub fn update(
        &mut self,
        event_id: &str,
        change: impl FnOnce(&mut InboxEntry),
    ) -> Option<InboxEntry> {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| *entry.event_id == *event_id)?;
        let before = entry.clone();
        change(entry);
        (*entry != before).then(|| entry.clone())
    }

    pub fn remove(&mut self, event_id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| *entry.event_id != *event_id);
        self.entries.len() != before
    }

    pub fn has_unread(&self, room_id: &str) -> bool {
        self.entries
            .iter()
            .any(|entry| !entry.read && *entry.room_id == *room_id)
    }

    pub fn read(
        &mut self,
        room_id: &str,
        part: &ReadPart,
        event_id: &str,
        sent_ms: Option<u64>,
    ) -> Vec<InboxEntry> {
        let place = self
            .entries
            .iter()
            .position(|entry| *entry.event_id == *event_id);
        self.entries
            .iter_mut()
            .enumerate()
            .filter(|(index, entry)| {
                let reached = match place {
                    Some(place) => *index >= place,
                    None => sent_ms.is_some_and(|sent| entry.timestamp_ms <= sent),
                };
                reached && !entry.read && *entry.room_id == *room_id && part.covers(entry)
            })
            .map(|(_, entry)| {
                entry.read = true;
                entry.clone()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{super::InboxReason, *};

    fn entry(id: &str, thread: Option<&str>, timestamp_ms: u64) -> InboxEntry {
        InboxEntry {
            room_id: "!a".into(),
            room_name: "A".into(),
            event_id: id.into(),
            thread_id: thread.map(Arc::from),
            sender_id: "@bob".into(),
            sender_name: "Bob".into(),
            sender_avatar: None,
            text: "Hi".into(),
            timestamp_ms,
            reason: InboxReason::Message,
            read: false,
        }
    }

    fn ids(entries: &[InboxEntry]) -> String {
        entries.iter().map(|entry| &*entry.event_id).collect()
    }

    #[test]
    fn live_and_loaded_entries_stay_in_order_without_duplicates() {
        let mut listed = Listed::default();
        listed.append(vec![entry("d", None, 40), entry("b", Some("root"), 20)]);
        listed.more = true;
        assert!(listed.add(&entry("e", None, 50)));
        assert!(listed.add(&entry("c", None, 30)));
        assert!(!listed.add(&entry("d", None, 40)));
        assert!(!listed.add(&entry("a", None, 10)));
        let page = vec![entry("b", None, 20), entry("a", None, 10)];
        assert_eq!(ids(&listed.append(page)), "a");
        assert_eq!(ids(&listed.entries), "edcba");
        assert_eq!(ids(&listed.read("!a", &ReadPart::Main, "c", None)), "ca");
        let thread = ReadPart::Thread("root".into());
        assert_eq!(ids(&listed.read("!a", &thread, "x", Some(25))), "b");
        assert!(listed.remove("d") && !listed.remove("d"));
        assert_eq!(
            ids(&listed.read("!a", &ReadPart::Everything, "x", Some(99))),
            "e"
        );
    }
}
