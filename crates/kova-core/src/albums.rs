mod mark;

use std::{ops::Range, sync::Arc};

use crate::{ListChange, MessageBody, TimelineItem};

pub(crate) use mark::{AlbumMark, marks, recall};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlbumPart {
    First,
    Middle,
    Last,
}

#[derive(Clone, Debug)]
enum Tile {
    Invisible,
    Deleted(Arc<str>),
    Picture(Picture),
    Other,
}

#[derive(Clone, Debug)]
struct Picture {
    mark: AlbumMark,
    sender_id: Arc<str>,
    sent_ms: u64,
    own: bool,
    replies: bool,
}

#[derive(Clone, Debug)]
struct Slot {
    tile: Tile,
    part: Option<AlbumPart>,
}

impl Slot {
    fn of(item: &TimelineItem) -> Self {
        let TimelineItem::Message(message) = item else {
            let tile = match item {
                TimelineItem::Hidden => Tile::Invisible,
                _ => Tile::Other,
            };
            return Self { tile, part: None };
        };
        if matches!(message.body, MessageBody::Redacted(_)) {
            return Self {
                tile: Tile::Deleted(message.sender_id.clone()),
                part: None,
            };
        }
        let fits = match &message.body {
            MessageBody::Image(image) => !image.sticker && !image.animated,
            MessageBody::Video(_) => true,
            _ => false,
        };
        let mark = message.album_mark.clone().filter(|_| fits);
        let tile = match mark {
            Some(mark) => Tile::Picture(Picture {
                mark,
                sender_id: message.sender_id.clone(),
                sent_ms: message.timestamp_ms,
                own: message.own,
                replies: message.reply.is_some(),
            }),
            None => Tile::Other,
        };
        Self {
            part: message.album.filter(|_| matches!(tile, Tile::Picture(_))),
            tile,
        }
    }

    fn picture(&self) -> Option<&Picture> {
        match &self.tile {
            Tile::Picture(picture) => Some(picture),
            Tile::Invisible | Tile::Deleted(_) | Tile::Other => None,
        }
    }
}

fn joins(above: &Picture, below: &Picture, read_until_ms: Option<u64>) -> bool {
    let starts_unread = read_until_ms
        .is_some_and(|read| !below.own && above.sent_ms <= read && below.sent_ms > read);
    above.sender_id == below.sender_id
        && above.mark.is_before(&below.mark)
        && !above.replies
        && !below.replies
        && !starts_unread
}

pub(crate) struct Update {
    pub index: usize,
    pub part: Option<AlbumPart>,
}

#[derive(Default)]
pub(crate) struct Albums {
    slots: Vec<Slot>,
    read_until_ms: Option<u64>,
}

impl Albums {
    pub fn arrange(items: &mut [TimelineItem]) -> Self {
        let mut albums = Self {
            slots: items.iter().map(Slot::of).collect(),
            read_until_ms: None,
        };
        for update in albums.settle(0..items.len()) {
            if let TimelineItem::Message(message) = &mut items[update.index] {
                message.album = update.part;
            }
        }
        albums
    }

    pub fn follow(&mut self, changes: &mut [ListChange<TimelineItem>]) -> Option<Vec<Update>> {
        let mut touched: Option<Range<usize>> = None;
        for change in changes {
            if let ListChange::Set {
                index,
                value: TimelineItem::Message(message),
            } = change
            {
                message.album = self.slots.get(*index).and_then(|slot| slot.part);
            }
            let (old, new) = change.map_ref(Slot::of).apply(&mut self.slots)?;
            let place = old.start..old.start + new;
            touched = Some(match touched {
                None => place,
                Some(known) => {
                    let moved = |index: usize| {
                        if index >= old.end {
                            index - old.len() + new
                        } else {
                            index.min(place.end)
                        }
                    };
                    moved(known.start).min(place.start)..moved(known.end).max(place.end)
                }
            });
        }
        Some(touched.map_or_else(Vec::new, |touched| self.settle(touched)))
    }

    pub fn rebuild(&mut self, items: &mut [TimelineItem]) {
        let read_until_ms = self.read_until_ms;
        *self = Self::arrange(items);
        if let Some(sent_ms) = read_until_ms {
            for update in self.read_until(sent_ms) {
                if let TimelineItem::Message(message) = &mut items[update.index] {
                    message.album = update.part;
                }
            }
        }
    }

    pub fn read_until(&mut self, sent_ms: u64) -> Vec<Update> {
        self.read_until_ms = Some(sent_ms);
        self.settle(0..self.slots.len())
    }

    fn settle(&mut self, touched: Range<usize>) -> Vec<Update> {
        let visible = |slot: &Slot| !matches!(slot.tile, Tile::Invisible | Tile::Deleted(_));
        let end = self.slots[touched.end..]
            .iter()
            .position(visible)
            .map_or(self.slots.len(), |next| touched.end + next + 1);
        let start = self.slots[..touched.start]
            .iter()
            .rposition(visible)
            .unwrap_or_default();
        let mut above = self.slots[..start]
            .iter()
            .rposition(visible)
            .filter(|index| self.joined(*index, start))
            .is_some();
        let mut updates = Vec::new();
        for index in start..end {
            if !visible(&self.slots[index]) {
                continue;
            }
            let below = self.slots[index + 1..]
                .iter()
                .position(visible)
                .is_some_and(|next| self.joined(index, index + 1 + next));
            let part = match (above, below) {
                (false, false) => None,
                (false, true) => Some(AlbumPart::First),
                (true, true) => Some(AlbumPart::Middle),
                (true, false) => Some(AlbumPart::Last),
            };
            above = below;
            let slot = &mut self.slots[index];
            if slot.part != part {
                slot.part = part;
                updates.push(Update { index, part });
            }
        }
        updates
    }

    fn joined(&self, above: usize, below: usize) -> bool {
        match (self.slots[above].picture(), self.slots[below].picture()) {
            (Some(first), Some(second)) => {
                let between = &self.slots[above + 1..below];
                joins(first, second, self.read_until_ms)
                    && between.iter().all(|slot| match &slot.tile {
                        Tile::Deleted(sender_id) => *sender_id == first.sender_id,
                        _ => true,
                    })
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{mark::mark, *};

    const BLANK: Slot = Slot {
        tile: Tile::Invisible,
        part: None,
    };
    const WALL: Slot = Slot {
        tile: Tile::Other,
        part: None,
    };

    fn deleted(sender: &str) -> Slot {
        Slot {
            tile: Tile::Deleted(sender.into()),
            part: None,
        }
    }

    fn picture(sender: &str, album: &str, index: usize) -> Slot {
        Slot {
            tile: Tile::Picture(Picture {
                mark: mark(album, index, 9),
                sender_id: sender.into(),
                sent_ms: index as u64 * 1000,
                own: false,
                replies: false,
            }),
            part: None,
        }
    }

    fn albums(slots: Vec<Slot>) -> Albums {
        let mut albums = Albums {
            slots,
            read_until_ms: None,
        };
        albums.settle(0..albums.slots.len());
        albums
    }

    fn shape(albums: &Albums) -> String {
        let letter = |slot: &Slot| match slot.part {
            None => '-',
            Some(AlbumPart::First) => 'f',
            Some(AlbumPart::Middle) => 'm',
            Some(AlbumPart::Last) => 'l',
        };
        albums.slots.iter().map(letter).collect()
    }

    #[test]
    fn only_pictures_of_one_send_form_an_album() {
        let reply = Slot {
            tile: Tile::Picture(Picture {
                mark: mark("x", 1, 9),
                sender_id: "a".into(),
                sent_ms: 2000,
                own: false,
                replies: true,
            }),
            part: None,
        };
        for (slots, expected) in [
            (vec![picture("a", "x", 1)], "-"),
            (
                vec![
                    picture("a", "x", 1),
                    BLANK,
                    picture("a", "x", 2),
                    picture("a", "x", 4),
                ],
                "f-ml",
            ),
            (vec![picture("a", "x", 1), picture("a", "y", 2)], "--"),
            (vec![picture("a", "x", 1), picture("a", "x", 1)], "--"),
            (vec![picture("a", "x", 2), picture("a", "x", 1)], "--"),
            (vec![picture("a", "x", 1), picture("b", "x", 2)], "--"),
            (
                vec![picture("a", "x", 1), WALL, picture("a", "x", 2)],
                "---",
            ),
            (
                vec![picture("a", "x", 0), reply, picture("a", "x", 2)],
                "---",
            ),
            (
                vec![picture("a", "x", 1), deleted("a"), picture("a", "x", 2)],
                "f-l",
            ),
            (
                vec![picture("a", "x", 1), deleted("b"), picture("a", "x", 2)],
                "---",
            ),
        ] {
            assert_eq!(shape(&albums(slots)), expected);
        }
        let mut unread = albums((1..4).map(|index| picture("a", "x", index)).collect());
        assert_eq!(unread.read_until(1000).len(), 2);
        assert_eq!(shape(&unread), "-fl");
    }

    #[test]
    fn live_changes_end_like_a_fresh_list_and_only_touch_neighbors() {
        let mut state = 7_usize;
        let mut random = |most: usize| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345) % (1 << 31);
            (state >> 8) % most
        };
        let mut live = albums(Vec::new());
        for step in 0..3000 {
            let slot = match random(7) {
                6 => deleted("a"),
                0 => WALL,
                1 => BLANK,
                kind => picture("a", if kind == 2 { "y" } else { "x" }, random(9)),
            };
            let length = live.slots.len();
            let index = random(length.max(1));
            let change = match random(5) {
                0 if length > 0 => ListChange::Remove { index },
                1 if length > 0 => ListChange::Set { index, value: slot },
                2 => ListChange::PushFront(slot),
                3 if length > 30 => ListChange::Truncate { length: 10 },
                _ => ListChange::Insert { index, value: slot },
            };
            let (old, new) = change.apply(&mut live.slots).unwrap();
            let updates = live.settle(old.start..old.start + new).len();
            let fresh = albums(
                live.slots
                    .iter()
                    .map(|slot| Slot {
                        part: None,
                        ..slot.clone()
                    })
                    .collect(),
            );
            assert_eq!(shape(&live), shape(&fresh), "step {step}");
            assert!(updates <= 3, "step {step}");
        }
    }
}
