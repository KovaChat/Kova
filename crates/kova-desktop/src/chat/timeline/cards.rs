use jiff::{Timestamp, tz::TimeZone};
use kova_core::{AlbumPart, Transfer};

use crate::transfers::Transfers;

use super::{super::search::day_start, Row, message::Start, starts_group};

const OTHER_DEVICE: &str = "other device";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line<'a> {
    Day(u64),
    Message {
        sender_id: &'a str,
        sent_ms: u64,
        part: Option<AlbumPart>,
    },
    Notice(u64),
    Hidden,
}

pub trait Lined {
    fn line(&self) -> Line<'_>;
}

impl Lined for Row {
    fn line(&self) -> Line<'_> {
        match self {
            Self::DayDivider { timestamp_ms, .. } => Line::Day(*timestamp_ms),
            Self::Message(row) => Line::Message {
                sender_id: &row.sender_id,
                sent_ms: row.timestamp_ms,
                part: row.sent_album,
            },
            Self::Notice(notice) => Line::Notice(notice.timestamp_ms()),
            Self::Hidden => Line::Hidden,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Above<'a> {
    Nothing,
    Day,
    Sent { sender_id: &'a str, sent_ms: u64 },
}

impl Above<'_> {
    pub fn start(self, sender_id: &str, sent_ms: u64, apart: bool) -> Start {
        let previous = match self {
            Self::Sent { sender_id, sent_ms } => Some((sender_id, sent_ms)),
            Self::Nothing | Self::Day => None,
        };
        if !starts_group(previous, sender_id, sent_ms, apart) {
            Start::Same
        } else if self == Self::Day {
            Start::Day
        } else {
            Start::Group
        }
    }
}

// The directly sent files of a conversation. They stand between the rows and
// aren't part of the timeline.
pub struct Cards<'a> {
    pub transfers: &'a Transfers,
    pub own_id: &'a str,
    pub user_id: &'a str,
    pub zone: &'a TimeZone,
    pub reached_start: bool,
}

impl<'a> Cards<'a> {
    pub fn after<R: Lined>(
        &self,
        rows: &[R],
        index: usize,
    ) -> impl DoubleEndedIterator<Item = &'a Transfer> {
        let begin = |row: &R| match row.line() {
            Line::Day(sent_ms) => self.midnight(sent_ms),
            Line::Message { sent_ms, .. } | Line::Notice(sent_ms) => Some(sent_ms),
            Line::Hidden => None,
        };
        let next = || rows[index + 1..].iter().find_map(begin);
        let (from, to) = match begin(&rows[index]) {
            None => (0, 0),
            Some(begins) => {
                let first = rows[..index].iter().all(|row| begin(row).is_none());
                let is_day = matches!(rows[index].line(), Line::Day(_));
                match (first, self.reached_start) {
                    (true, true) => (0, next().unwrap_or(u64::MAX)),
                    // Older messages of this day can still load.
                    (true, false) if is_day => (0, 0),
                    _ => (begins, next().unwrap_or(u64::MAX)),
                }
            }
        };
        self.transfers.between(self.user_id, from, to)
    }

    pub fn sender(&self, card: &'a Transfer) -> &'a str {
        match (card.incoming, *card.user_id == *self.own_id) {
            (false, _) => self.own_id,
            (true, false) => &card.user_id,
            (true, true) => OTHER_DEVICE,
        }
    }

    pub fn above(&self, card: &'a Transfer) -> Above<'a> {
        Above::Sent {
            sender_id: self.sender(card),
            sent_ms: card.at_ms,
        }
    }

    pub fn starts(
        &self,
        mut above: Above<'a>,
        found: impl Iterator<Item = &'a Transfer>,
    ) -> Vec<(Transfer, Start)> {
        found
            .map(|card| {
                let start = above.start(self.sender(card), card.at_ms, false);
                above = self.above(card);
                (card.clone(), start)
            })
            .collect()
    }

    // The album parts after a card are an album of their own.
    pub fn album_parts<R: Lined>(&self, rows: &[R]) -> Vec<(usize, Option<AlbumPart>)> {
        let mut parts = Vec::new();
        let mut run = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if let Line::Message {
                part: Some(part), ..
            } = row.line()
            {
                if part == AlbumPart::First {
                    finish(&mut run, &mut parts);
                }
                run.push(index);
            }
            if !run.is_empty() && self.after(rows, index).next().is_some() {
                finish(&mut run, &mut parts);
            }
        }
        finish(&mut run, &mut parts);
        parts
    }

    fn midnight(&self, sent_ms: u64) -> Option<u64> {
        let sent = Timestamp::from_millisecond(i64::try_from(sent_ms).ok()?).ok()?;
        day_start(sent.to_zoned_datetime(self.zone.clone()).date(), self.zone)
    }
}

fn finish(run: &mut Vec<usize>, parts: &mut Vec<(usize, Option<AlbumPart>)>) {
    let last = run.len().saturating_sub(1);
    parts.extend(run.drain(..).enumerate().map(|(place, index)| {
        let part = match place {
            _ if last == 0 => None,
            0 => Some(AlbumPart::First),
            _ if place == last => Some(AlbumPart::Last),
            _ => Some(AlbumPart::Middle),
        };
        (index, part)
    }));
}

pub fn above<'a, R: Lined>(rows: &'a [R], index: usize, cards: Option<&Cards<'a>>) -> Above<'a> {
    for (index, row) in rows[..index].iter().enumerate().rev() {
        if let Some(cards) = cards
            && let Some(card) = cards.after(rows, index).next_back()
        {
            return cards.above(card);
        }
        match row.line() {
            Line::Day(_) => return Above::Day,
            Line::Message {
                sender_id, sent_ms, ..
            } => return Above::Sent { sender_id, sent_ms },
            Line::Notice(_) => return Above::Nothing,
            Line::Hidden => {}
        }
    }
    Above::Nothing
}

#[cfg(test)]
mod tests {
    use AlbumPart::{First, Last, Middle};
    use kova_core::TransferStage;

    use super::*;

    const ME: &str = "@me:localhost";
    const BOB: &str = "@bob:localhost";
    const DAY_MS: u64 = 86_400_000;

    impl Lined for Line<'_> {
        fn line(&self) -> Line<'_> {
            *self
        }
    }

    fn card(at_ms: u64, incoming: bool) -> Transfer {
        Transfer {
            id: at_ms.to_string().into(),
            user_id: BOB.into(),
            name: "cat.zip".into(),
            size: 5,
            incoming,
            at_ms,
            stage: TransferStage::Declined,
        }
    }

    fn message(sender_id: &str, sent_ms: u64, part: Option<AlbumPart>) -> Line<'_> {
        Line::Message {
            sender_id,
            sent_ms,
            part,
        }
    }

    fn with<T>(cards: Vec<Transfer>, look: impl FnOnce(&Cards) -> T) -> T {
        look(&Cards {
            transfers: &Transfers::new(cards),
            own_id: ME,
            user_id: BOB,
            zone: &TimeZone::UTC,
            reached_start: true,
        })
    }

    fn starts(rows: &[Line], cards: Vec<Transfer>) -> Vec<Start> {
        with(cards, |cards| {
            rows.iter()
                .enumerate()
                .filter_map(|(index, row)| match row {
                    Line::Message {
                        sender_id, sent_ms, ..
                    } => Some(above(rows, index, Some(cards)).start(sender_id, *sent_ms, false)),
                    _ => None,
                })
                .collect()
        })
    }

    #[test]
    fn a_message_after_a_card_of_somebody_else_shows_its_sender() {
        use Start::{Day, Group, Same};
        let rows = [
            Line::Day(DAY_MS + 10),
            message(ME, DAY_MS + 10, None),
            Line::Hidden,
            message(ME, DAY_MS + 30, None),
        ];
        let at = |ms, incoming| card(DAY_MS + ms, incoming);
        assert_eq!(starts(&rows, vec![]), [Day, Same]);
        assert_eq!(starts(&rows, vec![at(20, false)]), [Day, Same]);
        assert_eq!(starts(&rows, vec![at(20, true)]), [Day, Group]);
        let both = vec![at(20, true), at(21, false)];
        assert_eq!(starts(&rows, both), [Day, Same]);
        assert_eq!(starts(&rows, vec![at(5, false)]), [Same, Same]);
        assert_eq!(starts(&rows, vec![at(5, true)]), [Group, Same]);
        assert_eq!(starts(&rows, vec![at(40, true)]), [Day, Same]);
    }

    #[test]
    fn a_card_stands_under_the_line_of_its_day() {
        let rows = [
            message(BOB, DAY_MS - 10, None),
            Line::Day(DAY_MS + 50),
            message(BOB, DAY_MS + 50, None),
        ];
        with(
            vec![card(DAY_MS - 5, true), card(DAY_MS + 5, true)],
            |cards| {
                let after = |index| cards.after(&rows, index).map(|card| card.at_ms).collect();
                let found: [Vec<u64>; 3] = [after(0), after(1), after(2)];
                assert_eq!(found, [vec![DAY_MS - 5], vec![DAY_MS + 5], vec![]]);
            },
        );
    }

    #[test]
    fn a_card_ends_an_album() {
        let rows = [(10, First), (20, Middle), (30, Middle), (40, Last)]
            .map(|(sent_ms, part)| message(BOB, sent_ms, Some(part)));
        let parts = |cards| {
            let parts = with(cards, |cards| cards.album_parts(&rows));
            parts.into_iter().map(|(_, part)| part).collect::<Vec<_>>()
        };
        let whole = [Some(First), Some(Middle), Some(Middle), Some(Last)];
        assert_eq!(parts(vec![]), whole);
        assert_eq!(parts(vec![card(50, true)]), whole);
        let halves = [Some(First), Some(Last), Some(First), Some(Last)];
        assert_eq!(parts(vec![card(25, false)]), halves);
        let alone = [None, Some(First), Some(Middle), Some(Last)];
        assert_eq!(parts(vec![card(15, false)]), alone);
    }
}
