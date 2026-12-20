use std::sync::{Arc, Mutex, MutexGuard};

use matrix_sdk::{
    Client, Room,
    ruma::{
        EventId, MilliSecondsSinceUnixEpoch, OwnedEventId, OwnedRoomId,
        events::receipt::{ReceiptThread, ReceiptType, SyncReceiptEvent},
    },
};
use rustc_hash::FxHashMap;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Event, privacy};

type Threads = FxHashMap<OwnedEventId, Vec<Mention>>;

struct Mention {
    event_id: OwnedEventId,
    sent: MilliSecondsSinceUnixEpoch,
}

#[derive(Clone)]
pub(crate) struct ThreadMentions {
    rooms: Arc<Mutex<FxHashMap<OwnedRoomId, Threads>>>,
    events: UnboundedSender<Event>,
}

impl ThreadMentions {
    pub fn start(client: &Client, events: UnboundedSender<Event>) -> Self {
        let mentions = Self {
            rooms: Arc::default(),
            events,
        };
        let handler = mentions.clone();
        client.add_event_handler(move |event: SyncReceiptEvent, room: Room| {
            let mentions = handler.clone();
            async move {
                if !mentions.lock().contains_key(room.room_id()) {
                    return;
                }
                let own = room.own_user_id();
                for (event_id, receipts) in &event.content.0 {
                    for kind in [ReceiptType::Read, ReceiptType::ReadPrivate] {
                        let receipt = receipts.get(&kind).and_then(|users| users.get(own));
                        match receipt.map(|receipt| &receipt.thread) {
                            Some(ReceiptThread::Thread(root)) => {
                                mentions.read(&room, Some(root), event_id).await;
                            }
                            Some(ReceiptThread::Unthreaded) => {
                                mentions.read(&room, None, event_id).await;
                            }
                            _ => {}
                        }
                    }
                }
            }
        });
        mentions
    }

    pub fn add(
        &self,
        room_id: OwnedRoomId,
        root: OwnedEventId,
        event_id: OwnedEventId,
        sent: MilliSecondsSinceUnixEpoch,
    ) {
        {
            let mut rooms = self.lock();
            let mentions = rooms.entry(room_id).or_default().entry(root).or_default();
            if mentions.iter().any(|mention| mention.event_id == event_id) {
                return;
            }
            mentions.push(Mention { event_id, sent });
        }
        self.send();
    }

    pub async fn mark_read(&self, room: &Room) {
        let newest: Vec<(OwnedEventId, OwnedEventId)> = self
            .lock()
            .get(room.room_id())
            .into_iter()
            .flatten()
            .filter_map(|(root, mentions)| {
                let newest = mentions.iter().max_by_key(|mention| mention.sent)?;
                Some((root.clone(), newest.event_id.clone()))
            })
            .collect();
        for (root, event_id) in newest {
            let thread = ReceiptThread::Thread(root);
            let _ = room
                .send_single_receipt(privacy::receipt_type(), thread, event_id)
                .await;
        }
    }

    async fn read(&self, room: &Room, root: Option<&EventId>, event_id: &EventId) {
        let Some(read) = self.sent(room, event_id).await else {
            return;
        };
        let changed = self
            .lock()
            .get_mut(room.room_id())
            .is_some_and(|threads| forget(threads, root, read));
        if changed {
            self.send();
        }
    }

    async fn sent(&self, room: &Room, event_id: &EventId) -> Option<MilliSecondsSinceUnixEpoch> {
        let known = self.lock().get(room.room_id()).and_then(|threads| {
            threads
                .values()
                .flatten()
                .find(|mention| mention.event_id == event_id)
                .map(|mention| mention.sent)
        });
        match known {
            Some(sent) => Some(sent),
            None => room
                .load_or_fetch_event(event_id, None)
                .await
                .ok()?
                .raw()
                .get_field("origin_server_ts")
                .ok()?,
        }
    }

    fn send(&self) {
        let totals = self
            .lock()
            .iter()
            .filter_map(|(room, threads)| {
                let total: usize = threads.values().map(Vec::len).sum();
                let total = u32::try_from(total).ok().filter(|total| *total > 0)?;
                Some((Arc::from(room.as_str()), total))
            })
            .collect();
        let _ = self.events.send(Event::ThreadMentions(Arc::new(totals)));
    }

    fn lock(&self) -> MutexGuard<'_, FxHashMap<OwnedRoomId, Threads>> {
        self.rooms
            .lock()
            .expect("thread mentions lock is not poisoned")
    }
}

fn forget(threads: &mut Threads, root: Option<&EventId>, read: MilliSecondsSinceUnixEpoch) -> bool {
    let mut changed = false;
    threads.retain(|thread, mentions| {
        if root.is_none_or(|root| root == thread) {
            let before = mentions.len();
            mentions.retain(|mention| mention.sent > read);
            changed |= mentions.len() != before;
        }
        !mentions.is_empty()
    });
    changed
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{UInt, event_id};

    use super::*;

    fn at(milliseconds: u32) -> MilliSecondsSinceUnixEpoch {
        MilliSecondsSinceUnixEpoch(UInt::from(milliseconds))
    }

    fn mention(event_id: &EventId, sent: u32) -> Mention {
        Mention {
            event_id: event_id.to_owned(),
            sent: at(sent),
        }
    }

    #[test]
    fn receipts_clear_only_the_mentions_they_cover() {
        let (one, two) = (event_id!("$one"), event_id!("$two"));
        let mut threads = Threads::default();
        threads.insert(
            one.to_owned(),
            vec![mention(event_id!("$a"), 10), mention(event_id!("$b"), 30)],
        );
        threads.insert(two.to_owned(), vec![mention(event_id!("$c"), 20)]);
        assert!(!forget(&mut threads, None, at(5)));
        assert!(forget(&mut threads, Some(one), at(25)));
        assert_eq!((threads[one].len(), threads[two].len()), (1, 1));
        assert!(forget(&mut threads, None, at(20)));
        assert!(threads.contains_key(one) && !threads.contains_key(two));
    }
}
