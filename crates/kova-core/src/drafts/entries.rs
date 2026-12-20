use std::collections::{BTreeMap, BTreeSet};

use matrix_sdk::Client;
use serde::{Deserialize, Serialize};

use crate::{Error, clock, vault};

use super::{Draft, DraftTarget, SAVE_ACTION, message_id};

const STORE_KEY: &[u8] = b"dev.kova.drafts";
const MAX_TEXT_BYTES: usize = 16 * 1024;
const FORGET_SENT_AFTER_MS: u64 = 90 * 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) struct Place {
    pub room: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    #[serde(flatten)]
    place: Place,
    #[serde(default)]
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reply: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edit: Option<String>,
    changed_ms: u64,
}

impl Entry {
    fn new(place: Place, draft: &Draft, changed_ms: u64) -> Self {
        let sent = |id: &crate::MessageId| id.event_id().map(str::to_owned);
        let (reply, edit) = match &draft.target {
            _ if draft.text.trim().is_empty() => (None, None),
            DraftTarget::New => (None, None),
            DraftTarget::Reply(id) => (sent(id), None),
            DraftTarget::Edit(id) => (None, sent(id)),
        };
        let text = if draft.text.trim().is_empty() {
            String::new()
        } else {
            draft.text.clone()
        };
        Self {
            place,
            text,
            reply,
            edit,
            changed_ms,
        }
    }

    fn is_worth_keeping(&self, oldest_sent_ms: u64) -> bool {
        !self.text.is_empty() || self.changed_ms > oldest_sent_ms
    }

    fn is_same(&self, other: &Self) -> bool {
        (&self.text, &self.reply, &self.edit) == (&other.text, &other.reply, &other.edit)
    }

    fn draft(&self) -> Draft {
        let id = |id: &Option<String>| id.as_deref().and_then(message_id);
        Draft {
            text: self.text.clone(),
            target: match (id(&self.edit), id(&self.reply)) {
                (Some(id), _) => DraftTarget::Edit(id),
                (None, Some(id)) => DraftTarget::Reply(id),
                (None, None) => DraftTarget::New,
            },
        }
    }
}

#[derive(Default)]
pub(super) struct Entries {
    known: BTreeMap<Place, Entry>,
    received: BTreeSet<Place>,
}

impl Entries {
    pub async fn load(client: &Client) -> Self {
        let entries: Vec<Entry> = client
            .state_store()
            .get_custom_value(STORE_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let oldest = oldest_sent();
        Self {
            known: entries
                .into_iter()
                .filter(|entry| entry.is_worth_keeping(oldest))
                .map(|entry| (entry.place.clone(), entry))
                .collect(),
            received: BTreeSet::new(),
        }
    }

    pub async fn save(&self, client: &Client) -> Result<(), Error> {
        let entries: Vec<&Entry> = self.known.values().collect();
        let bytes =
            serde_json::to_vec(&entries).map_err(|error| Error::matrix(SAVE_ACTION)(&error))?;
        client
            .state_store()
            .set_custom_value(STORE_KEY, bytes)
            .await
            .map(drop)
            .map_err(|error| Error::matrix(SAVE_ACTION)(&error))
    }

    pub fn write(&mut self, place: Place, draft: &Draft, now_ms: u64) -> bool {
        if draft.text.len() > MAX_TEXT_BYTES {
            return false;
        }
        let known = self.known.get(&place);
        let changed_ms = now_ms.max(known.map_or(0, |known| known.changed_ms + 1));
        let entry = Entry::new(place.clone(), draft, changed_ms);
        let same = match known {
            Some(known) => known.is_same(&entry),
            None => entry.text.is_empty(),
        };
        if !same {
            self.received.remove(&place);
            self.known.insert(place, entry);
        }
        !same
    }

    pub fn take_received(&mut self) -> Vec<(Place, Draft)> {
        std::mem::take(&mut self.received)
            .into_iter()
            .filter_map(|place| {
                let draft = self.known.get(&place)?.draft();
                Some((place, draft))
            })
            .collect()
    }
}

impl vault::Contents for Entries {
    fn merge(&mut self, json: &str) -> bool {
        let entries: Vec<Entry> = serde_json::from_str(json).unwrap_or_default();
        let oldest = oldest_sent();
        let mut changed = false;
        for entry in entries {
            if !entry.is_worth_keeping(oldest) {
                continue;
            }
            let known = self.known.get(&entry.place);
            if known.is_some_and(|known| known.changed_ms >= entry.changed_ms) {
                continue;
            }
            if known.is_none_or(|known| !known.is_same(&entry)) {
                self.received.insert(entry.place.clone());
            }
            self.known.insert(entry.place.clone(), entry);
            changed = true;
        }
        changed
    }

    fn bucket(&self, bucket: u8) -> String {
        let entries: Vec<&Entry> = self
            .known
            .values()
            .filter(|entry| vault::bucket_of(&entry.place.room) == bucket)
            .collect();
        serde_json::to_string(&entries).expect("entries serialize")
    }
}

fn oldest_sent() -> u64 {
    clock::now_ms().saturating_sub(FORGET_SENT_AFTER_MS)
}

#[cfg(test)]
mod tests {
    use vault::Contents;

    use super::*;

    fn place() -> Place {
        Place {
            room: "!room:localhost".into(),
            thread: None,
        }
    }

    fn draft(text: &str) -> Draft {
        Draft {
            text: text.into(),
            target: DraftTarget::New,
        }
    }

    fn at(offset: u64) -> u64 {
        clock::now_ms() + offset
    }

    fn send(from: &Entries, to: &mut Entries) -> Vec<(Place, Draft)> {
        for bucket in vault::all() {
            to.merge(&from.bucket(bucket));
        }
        to.take_received()
    }

    #[test]
    fn the_newest_draft_wins_and_comes_back_once() {
        let (mut phone, mut desktop) = (Entries::default(), Entries::default());
        assert!(phone.write(place(), &draft("from the phone"), at(10_000)));
        assert!(!phone.write(place(), &draft("from the phone"), at(11_000)));
        assert_eq!(
            send(&phone, &mut desktop),
            [(place(), draft("from the phone"))]
        );
        assert!(send(&phone, &mut desktop).is_empty());

        assert!(desktop.write(place(), &draft("finished here"), at(5_000)));
        assert!(send(&phone, &mut desktop).is_empty());
        assert_eq!(
            send(&desktop, &mut phone),
            [(place(), draft("finished here"))]
        );
    }

    #[test]
    fn a_sent_draft_does_not_return_from_a_device_that_was_away() {
        let (mut phone, mut desktop) = (Entries::default(), Entries::default());
        phone.write(place(), &draft("hello"), at(10_000));
        send(&phone, &mut desktop);
        desktop.write(place(), &Draft::default(), at(20_000));
        assert!(send(&phone, &mut desktop).is_empty());
        assert_eq!(send(&desktop, &mut phone), [(place(), Draft::default())]);
    }

    #[test]
    fn replies_and_threads_survive_the_trip() {
        let (mut phone, mut desktop) = (Entries::default(), Entries::default());
        let place = Place {
            thread: Some("$root".into()),
            ..place()
        };
        let reply = Draft {
            text: "yes".into(),
            target: DraftTarget::Reply(message_id("$message").unwrap()),
        };
        phone.write(place.clone(), &reply, at(1_000));
        assert_eq!(send(&phone, &mut desktop), [(place, reply)]);
    }

    #[test]
    fn a_huge_draft_stays_on_this_device() {
        let mut phone = Entries::default();
        assert!(!phone.write(place(), &draft(&"a".repeat(MAX_TEXT_BYTES + 1)), at(1_000)));
    }
}
