use matrix_sdk::ruma::{EventId, TransactionId, events::room::MediaSource};
use matrix_sdk_ui::timeline::TimelineEventItemId;

use super::*;
use crate::{Image, MediaRef, MediaVisibility, Message, MessageBody, MessageId, SendState};

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const WAITING: &str = "waiting";

fn message(id: TimelineEventItemId, sent_ms: u64) -> TimelineItem {
    TimelineItem::Message(Box::new(Message {
        id: MessageId(id),
        sender_id: "@a:x".into(),
        sender_name: "a".into(),
        sender_avatar: None,
        timestamp_ms: sent_ms,
        body: MessageBody::Unsupported,
        edited: false,
        own: false,
        mentions_me: false,
        state: SendState::Sent,
        failure: None,
        upload_percent: None,
        warning: None,
        editable: false,
        notice: false,
        forwarded: None,
        reply: None,
        reactions: Vec::new(),
        thread: None,
        read_by: Vec::new(),
        links: Vec::new(),
        media: MediaVisibility::None,
        album: None,
        album_mark: None,
    }))
}

fn sent(number: u64) -> TimelineItem {
    let id = EventId::parse(format!("$e{number}")).unwrap();
    message(TimelineEventItemId::EventId(id), number)
}

fn waiting() -> TimelineItem {
    let id = <&TransactionId>::from(WAITING).to_owned();
    message(TimelineEventItemId::TransactionId(id), u64::MAX)
}

fn day(sent_ms: u64) -> TimelineItem {
    TimelineItem::DayDivider {
        timestamp_ms: sent_ms,
    }
}

fn all(numbers: impl IntoIterator<Item = u64>) -> Vec<TimelineItem> {
    numbers.into_iter().map(sent).collect()
}

fn told(items: &[TimelineItem]) -> Vec<String> {
    let tell = |item: &TimelineItem| match item {
        TimelineItem::DayDivider { timestamp_ms } => format!("day {}", timestamp_ms / DAY_MS),
        TimelineItem::Message(message) if message.id.event_id().is_none() => WAITING.into(),
        TimelineItem::Message(message) => message.timestamp_ms.to_string(),
        TimelineItem::Notice(_) | TimelineItem::Hidden => "other".into(),
    };
    items.iter().map(tell).collect()
}

struct Screen {
    list: SteadyList,
    source: Vec<TimelineItem>,
    shown: Vec<TimelineItem>,
}

impl Screen {
    fn new(items: Vec<TimelineItem>) -> Self {
        let mut list = SteadyList::new(places(&items));
        list.zone = TimeZone::UTC;
        Self {
            list,
            source: items.clone(),
            shown: items,
        }
    }

    fn take(&mut self, changes: Vec<Change>) -> usize {
        let before = self.source.clone();
        for change in &changes {
            change.clone().apply(&mut self.source).unwrap();
        }
        let changes = self.list.update(changes, || before).unwrap();
        self.draw(changes)
    }

    fn finish(&mut self) {
        let changes = self.list.finish();
        self.draw(changes);
    }

    fn draw(&mut self, changes: Vec<Change>) -> usize {
        let count = changes.len();
        for change in changes {
            change.apply(&mut self.shown).unwrap();
        }
        count
    }

    fn empty(&mut self, items: Vec<TimelineItem>) -> usize {
        self.take(vec![ListChange::Clear, ListChange::Append(items)])
    }

    // History comes back in pages, from the end.
    fn load(&mut self, page: Vec<TimelineItem>) -> usize {
        self.take(page.into_iter().rev().map(ListChange::PushFront).collect())
    }
}

fn numbers(items: &[TimelineItem]) -> Vec<u64> {
    let number = |item: &TimelineItem| match item {
        TimelineItem::Message(message) => Some(message.timestamp_ms),
        _ => None,
    };
    items.iter().filter_map(number).collect()
}

#[test]
fn a_burst_shows_at_once_and_the_gap_closes_when_history_comes() {
    let mut screen = Screen::new(all(0..70));
    assert_eq!(screen.empty(all(95..115)), 20);
    assert_eq!(
        numbers(&screen.shown),
        (0..70).chain(95..115).collect::<Vec<_>>()
    );
    assert!(screen.list.gap_until().is_some());
    assert_eq!(screen.load(all(80..95)), 15);
    assert!(screen.list.gap_until().is_some());
    screen.load(all(50..80));
    assert_eq!(numbers(&screen.shown), (0..115).collect::<Vec<_>>());
    assert!(screen.list.gap_until().is_none() && screen.list.rebuilding.is_some());
    assert_eq!(screen.take(vec![ListChange::PushBack(sent(115))]), 1);
    screen.load(all(0..50));
    assert!(screen.list.rebuilding.is_none() && !screen.list.shortened);
    assert_eq!(numbers(&screen.shown), (0..116).collect::<Vec<_>>());
}

#[test]
fn a_gap_that_stays_open_leaves_only_the_new_messages() {
    let mut screen = Screen::new(all(0..70));
    screen.empty(all(95..115));
    screen.finish();
    assert_eq!(numbers(&screen.shown), (95..115).collect::<Vec<_>>());
    assert!(screen.list.shortened);
    screen.load(all(50..95));
    assert_eq!(numbers(&screen.shown), (50..115).collect::<Vec<_>>());
}

#[test]
fn a_second_burst_keeps_the_first_one_and_the_patience() {
    let mut screen = Screen::new(all(0..70));
    screen.empty(all(80..90));
    let until = screen.list.gap_until();
    screen.empty(all(95..99));
    assert_eq!(screen.list.gap_until(), until);
    let shown = (0..70).chain(80..90).chain(95..99);
    assert_eq!(numbers(&screen.shown), shown.collect::<Vec<_>>());
}

#[test]
fn a_message_that_is_being_sent_stays_at_the_end_and_comes_once() {
    let mut items = all(0..40);
    items.push(waiting());
    let mut screen = Screen::new(items);
    let mut burst = all(60..64);
    burst.push(waiting());
    screen.empty(burst);
    let told_now = told(&screen.shown);
    assert_eq!(told_now.iter().filter(|row| *row == WAITING).count(), 1);
    assert_eq!(told_now.last().unwrap(), WAITING);
    screen.take(vec![ListChange::Set {
        index: 4,
        value: sent(64),
    }]);
    let shown = (0..40).chain(60..65);
    assert_eq!(numbers(&screen.shown), shown.collect::<Vec<_>>());
}

#[test]
fn a_day_has_one_line() {
    let (first, second) = (10, DAY_MS + 10);
    let mut screen = Screen::new(vec![day(first), sent(first), day(second), sent(second)]);
    screen.empty(vec![day(second + 5), sent(second + 5)]);
    assert_eq!(
        told(&screen.shown)
            .iter()
            .filter(|row| *row == "day 1")
            .count(),
        1
    );
    screen.empty(vec![day(2 * DAY_MS), sent(2 * DAY_MS)]);
    let days = ["day 0", "day 1", "day 2"];
    let shown = told(&screen.shown);
    let lines: Vec<_> = shown.iter().filter(|row| row.starts_with("day")).collect();
    assert_eq!(lines, days);
}

struct Random(u32);

impl Random {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.0 >> 16) as usize % most
    }
}

#[test]
fn shown_messages_are_complete_in_order_and_never_twice() {
    let mut random = Random(11);
    let mut screen = Screen::new(all(0..60));
    let (mut newest, mut oldest, mut sends) = (60_u64, 0_u64, false);
    let (mut gaps, mut closed) = (0, 0);
    for _ in 0..4_000 {
        match random.below(12) {
            0 => {
                newest += random.below(60) as u64;
                oldest = newest;
                newest += 1 + random.below(20) as u64;
                let mut burst = all(oldest..newest);
                burst.extend(sends.then(waiting));
                screen.empty(burst);
                gaps += usize::from(screen.list.gap_until().is_some());
            }
            1 if !sends => {
                screen.take(vec![ListChange::PushBack(waiting())]);
                sends = true;
            }
            2 if sends => {
                let index = screen.source.len() - 1;
                let value = sent(newest);
                screen.take(vec![ListChange::Set { index, value }]);
                (newest, sends) = (newest + 1, false);
            }
            3 if random.below(4) == 0 => screen.finish(),
            4..7 => {
                let index = screen.source.len() - usize::from(sends);
                let value = sent(newest);
                screen.take(vec![ListChange::Insert { index, value }]);
                newest += 1;
            }
            _ => {
                let page = oldest.saturating_sub(random.below(50) as u64)..oldest;
                oldest = page.start;
                let gap = screen.list.gap_until().is_some();
                screen.load(all(page));
                closed += usize::from(gap && screen.list.gap_until().is_none());
            }
        }
        let mut shown = numbers(&screen.shown);
        assert_eq!(shown.contains(&u64::MAX), sends);
        if sends {
            assert_eq!(shown.pop(), Some(u64::MAX));
        }
        assert!(shown.is_sorted_by(|one, next| one < next));
        assert!(shown.ends_with(&(oldest..newest).collect::<Vec<_>>()));
        if screen.list.gap_until().is_none()
            && let Some(first) = shown.first()
        {
            assert_eq!(shown.len() as u64, newest - first);
        }
        if screen.list.rebuilding.is_none() {
            assert_eq!(told(&screen.shown), told(&screen.source));
        }
    }
    assert!(gaps > 100 && closed > 50, "{gaps} {closed}");
}

#[test]
fn a_reloaded_list_changes_only_where_it_differs() {
    let applied = |shown: &[u64], next: &[u64]| {
        let changes = difference(shown, next, next.to_vec(), |_, _| false);
        let mut list = shown.to_vec();
        for change in changes.clone() {
            change.apply(&mut list).unwrap();
        }
        assert_eq!(list, next);
        changes.len()
    };
    for (next, steps) in [
        (vec![1, 3, 5], 2),
        (vec![0, 1, 2, 3, 9, 4, 5, 6], 3),
        (vec![7, 8], 7),
        (vec![], 5),
        (vec![1, 2, 3, 4, 5], 0),
    ] {
        assert_eq!(applied(&[1, 2, 3, 4, 5], &next), steps);
    }
    applied(&[1, 3, 5], &[5, 3, 1]);
    applied(&[1, 1, 2], &[1, 2]);
    applied(&[2, 2, 3, 2], &[2, 3, 2, 2, 5]);
}

fn picture(number: u64, index: usize) -> TimelineItem {
    let mut item = sent(number);
    let TimelineItem::Message(message) = &mut item else {
        unreachable!("sent makes messages");
    };
    message.body = MessageBody::Image(Image {
        media: MediaRef::new(&MediaSource::Plain("mxc://x/a".into())),
        name: "a.png".into(),
        width: None,
        height: None,
        size: None,
        animated: false,
        blurhash: None,
        caption: None,
        sticker: false,
    });
    let mark = serde_json::json!({ "id": "x", "index": index, "count": 3 });
    message.album_mark = serde_json::from_value(mark).unwrap();
    item
}

#[test]
fn an_album_goes_on_behind_the_old_messages() {
    let mut items = all(0..40);
    items.extend([picture(40, 0), picture(41, 1)]);
    Albums::arrange(&mut items);
    let mut screen = Screen::new(items);
    let parts = |items: &[TimelineItem]| -> Vec<AlbumPart> {
        places(items).iter().filter_map(|row| row.part).collect()
    };
    assert_eq!(parts(&screen.shown), [AlbumPart::First, AlbumPart::Last]);
    screen.empty(vec![picture(42, 2), sent(43)]);
    let whole = [AlbumPart::First, AlbumPart::Middle, AlbumPart::Last];
    assert_eq!(parts(&screen.shown), whole);
    screen.finish();
    assert!(parts(&screen.shown).is_empty());
}
