use std::hash::{DefaultHasher, Hash, Hasher};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use matrix_sdk_ui::timeline::TimelineEventItemId;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{ListChange, TimelineItem};

const ANCHOR_BIT: u64 = 1;

#[derive(Clone)]
pub(super) struct Row {
    pub item: TimelineItem,
    pub fresh: bool,
}

impl Row {
    pub fn new(item: TimelineItem) -> Self {
        Self { item, fresh: true }
    }
}

pub(super) struct Joined {
    pub items: Vec<TimelineItem>,
    // How many of the old rows still stand in front.
    pub kept: usize,
    // The new list reaches back over the first gap.
    pub closed: bool,
}

// Puts the new list behind the part of the old one that it doesn't reach back to yet.
// Messages that are being sent only count in the new list, because they get a new ID.
// The edge is the last old message before the first gap.
pub(super) fn join(
    old: &[TimelineItem],
    edge: Option<u64>,
    list: &[Row],
    zone: &TimeZone,
) -> Joined {
    let places: FxHashMap<u64, usize> = old
        .iter()
        .enumerate()
        .filter(|(_, item)| !is_local(item))
        .map(|(index, item)| (key(item), index))
        .filter(|(key, _)| is_anchor(*key))
        .collect();
    let keys: FxHashSet<u64> = list.iter().map(|row| key(&row.item)).collect();
    let met = list
        .iter()
        .filter(|row| !is_local(&row.item))
        .find_map(|row| places.get(&key(&row.item)).copied());
    let mut items: Vec<TimelineItem> = old[..met.unwrap_or(old.len())]
        .iter()
        .filter(|item| {
            let key = key(item);
            !is_local(item) && !(is_anchor(key) && keys.contains(&key))
        })
        .cloned()
        .collect();
    let is_day = |item: &TimelineItem| matches!(item, TimelineItem::DayDivider { .. });
    let starts = list.iter().position(|row| is_anchor(key(&row.item)));
    let starts = starts.unwrap_or(list.len());
    let mut dated = None;
    if let Some(day) = list[..starts].iter().find(|row| is_day(&row.item)) {
        while items.last().is_some_and(is_day) {
            items.pop();
        }
        let last = items.iter().rev().find_map(sent_ms);
        dated = last.map(|last| date(last, zone) == date(sent_ms(&day.item).unwrap_or(last), zone));
    }
    let kept = items.len();
    let repeated =
        |index: usize| index < starts && dated == Some(true) && is_day(&list[index].item);
    items.extend(
        (0..list.len())
            .filter(|index| !repeated(*index))
            .map(|index| list[index].item.clone()),
    );
    Joined {
        items,
        kept,
        closed: met.is_some_and(|met| edge.and_then(|edge| places.get(&edge)) >= Some(&met)),
    }
}

pub(super) fn edge(items: &[TimelineItem]) -> Option<u64> {
    let sent = items.iter().rev().filter(|item| !is_local(item));
    sent.map(key).find(|key| is_anchor(*key))
}

pub(super) fn loses(old: &[TimelineItem], list: &[TimelineItem]) -> bool {
    let keys: FxHashSet<u64> = list.iter().map(key).collect();
    old.iter()
        .filter(|item| !is_local(item))
        .map(key)
        .any(|key| is_anchor(key) && !keys.contains(&key))
}

fn date(sent_ms: u64, zone: &TimeZone) -> Option<Date> {
    let sent = Timestamp::from_millisecond(i64::try_from(sent_ms).ok()?).ok()?;
    Some(zone.to_datetime(sent).date())
}

fn sent_ms(item: &TimelineItem) -> Option<u64> {
    match item {
        TimelineItem::DayDivider { timestamp_ms } => Some(*timestamp_ms),
        TimelineItem::Message(message) => Some(message.timestamp_ms),
        TimelineItem::Notice(notice) => Some(notice.timestamp_ms),
        TimelineItem::Hidden => None,
    }
}

fn is_local(item: &TimelineItem) -> bool {
    matches!(item, TimelineItem::Message(message)
        if matches!(message.id.0, TimelineEventItemId::TransactionId(_)))
}

pub(super) fn is_anchor(key: u64) -> bool {
    key & ANCHOR_BIT != 0
}

// The steps from the shown rows to the wanted ones. Rows that are in both and keep
// their order stay, and are only set again when they changed.
pub(super) fn difference<T>(
    shown: &[u64],
    wanted: &[u64],
    values: Vec<T>,
    changed: impl Fn(usize, usize) -> bool,
) -> Vec<ListChange<T>> {
    let places = matched(shown, wanted);
    let stays: FxHashSet<usize> = places.iter().copied().flatten().collect();
    let removed = (0..shown.len())
        .rev()
        .filter(|index| !stays.contains(index))
        .map(|index| ListChange::Remove { index });
    let placed = values
        .into_iter()
        .enumerate()
        .filter_map(|(index, value)| match places[index] {
            Some(before) => changed(before, index).then_some(ListChange::Set { index, value }),
            None => Some(ListChange::Insert { index, value }),
        });
    removed.chain(placed).collect()
}

fn matched(shown: &[u64], wanted: &[u64]) -> Vec<Option<usize>> {
    let anchors: FxHashMap<u64, usize> = shown
        .iter()
        .enumerate()
        .filter(|(_, key)| is_anchor(**key))
        .map(|(index, key)| (*key, index))
        .collect();
    let mut next = 0;
    let mut places: Vec<Option<usize>> = wanted
        .iter()
        .map(|key| {
            let place = *anchors.get(key).filter(|place| **place >= next)?;
            next = place + 1;
            Some(place)
        })
        .collect();
    let mut limits = vec![shown.len(); wanted.len()];
    for index in (1..wanted.len()).rev() {
        limits[index - 1] = places[index].unwrap_or(limits[index]);
    }
    // Day lines and hidden rows look alike, so they are matched between the anchors.
    let mut next = 0;
    for (index, place) in places.iter_mut().enumerate() {
        if place.is_none() && !is_anchor(wanted[index]) {
            let between = &shown[next..limits[index].max(next)];
            *place = between
                .iter()
                .position(|key| *key == wanted[index])
                .map(|found| next + found);
        }
        next = place.map_or(next, |place| place + 1);
    }
    places
}

pub(super) fn key(item: &TimelineItem) -> u64 {
    let mut hasher = DefaultHasher::new();
    std::mem::discriminant(item).hash(&mut hasher);
    match item {
        TimelineItem::DayDivider { timestamp_ms } => timestamp_ms.hash(&mut hasher),
        TimelineItem::Message(message) => message.id.hash(&mut hasher),
        TimelineItem::Notice(notice) => {
            notice.timestamp_ms.hash(&mut hasher);
            notice.sender_id.hash(&mut hasher);
            notice.subject_id.hash(&mut hasher);
        }
        TimelineItem::Hidden => {}
    }
    let hash = hasher.finish() & !ANCHOR_BIT;
    match item {
        TimelineItem::Message(_) | TimelineItem::Notice(_) => hash | ANCHOR_BIT,
        TimelineItem::DayDivider { .. } | TimelineItem::Hidden => hash,
    }
}
