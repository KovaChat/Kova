mod join;

use std::{pin::pin, sync::Arc, time::Duration};

use futures_util::{FutureExt, Stream, StreamExt};
use jiff::tz::TimeZone;
use kova_platform::{task::JoinHandle, time::Instant};
use matrix_sdk_ui::{
    eyeball_im::{Vector, VectorDiff},
    timeline::{Timeline, TimelineItem as SdkTimelineItem},
};
use tokio::sync::{Notify, oneshot};

use crate::{
    AlbumPart, Error, ListChange, TimelineItem,
    albums::{Albums, Update},
    media_previews::{self, Curtain},
    originals::Originals,
};
use join::{Row, difference, is_anchor, join, key};

const ACTION: &str = "keep the messages in step";
const PAGE_EVENTS: u16 = 50;
const MAX_PAGES: usize = 20;
const ANCHORS: usize = 5;
const ANCHOR_SHARE: usize = 10;
const LONGEST_GAP: Duration = Duration::from_secs(5);

type Change = ListChange<TimelineItem>;
type Diffs = Vec<VectorDiff<Arc<SdkTimelineItem>>>;
pub(crate) type Shown = (Vec<Place>, Albums, Option<oneshot::Receiver<u64>>);

pub(crate) struct Sent {
    pub changes: Vec<Change>,
    // Older messages left the list, so there is history to load again.
    pub shortened: bool,
}

// The SDK empties a timeline when it missed messages, and loads it again from the end.
// The old messages stay in front of the new ones until they are back.
pub(crate) async fn forward(
    timeline: &Arc<Timeline>,
    curtain: Curtain,
    (items, stream): (
        Vector<Arc<SdkTimelineItem>>,
        impl Stream<Item = Vec<VectorDiff<Arc<SdkTimelineItem>>>>,
    ),
    (read, again): (&Notify, &Notify),
    (shown, albums, mut read_until): Shown,
    mut send: impl FnMut(Sent) -> bool,
) {
    let mut redraws = curtain.changes();
    let mut source = Source {
        items,
        originals: Originals::new(timeline.clone(), curtain).await,
        albums,
        list: SteadyList::new(shown),
    };
    let mut reload: Option<JoinHandle<()>> = None;
    let mut stream = pin!(stream);
    loop {
        let reloaded = async {
            match &mut reload {
                Some(running) => drop(running.await),
                None => std::future::pending().await,
            }
        };
        let gap = source.list.gap_until();
        let patience = async {
            match gap {
                Some(until) => kova_platform::time::sleep_until(until).await,
                None => std::future::pending().await,
            }
        };
        let changes = tokio::select! {
            diffs = stream.next() => match diffs {
                Some(diffs) => source.take(diffs),
                None => return,
            },
            change = media_previews::next_change(&mut redraws) => source.redraw(&change),
            sent_ms = read_until_known(&mut read_until) => source.read_until(sent_ms),
            () = reloaded => {
                let mut changes = Some(Vec::new());
                while let Some(Some(diffs)) = stream.next().now_or_never() {
                    let more = source.take(diffs);
                    changes = changes.zip(more).map(|(mut all, more)| {
                        all.extend(more);
                        all
                    });
                }
                changes.map(|mut changes| {
                    changes.extend(source.list.finish());
                    changes
                })
            }
            () = patience => Some(source.list.finish()),
            () = again.notified() => Some(source.again()),
        };
        let changes = changes.unwrap_or_else(|| {
            drop(Error::text(ACTION, "the changes don't fit"));
            source.whole()
        });
        match (source.list.rebuilding.is_some(), &reload) {
            (true, None) => reload = Some(kova_platform::task::spawn(load_again(timeline.clone()))),
            (false, Some(running)) => {
                running.abort();
                reload = None;
            }
            _ => {}
        }
        let shortened = std::mem::take(&mut source.list.shortened);
        if shortened || !changes.is_empty() {
            if !send(Sent { changes, shortened }) {
                return;
            }
            read.notify_one();
        }
    }
}

struct Source {
    items: Vector<Arc<SdkTimelineItem>>,
    originals: Originals,
    albums: Albums,
    list: SteadyList,
}

impl Source {
    fn take(&mut self, diffs: Diffs) -> Option<Vec<Change>> {
        let before = self.items.clone();
        for diff in &diffs {
            diff.clone().apply(&mut self.items);
        }
        let mut changes = self.originals.changes(diffs);
        let updates = self.albums.follow(&mut changes)?;
        changes.extend(self.regrouped(updates));
        let originals = &self.originals;
        let before = || before.iter().map(|item| originals.convert(item)).collect();
        self.list.update(changes, before)
    }

    fn redraw(&mut self, change: &media_previews::Change) -> Option<Vec<Change>> {
        let convert = |item: &SdkTimelineItem| self.originals.convert(item);
        let mut redrawn = media_previews::redrawn(change, &self.items, convert);
        self.albums.follow(&mut redrawn)?;
        self.list.update(redrawn, Vec::new)
    }

    fn read_until(&mut self, sent_ms: u64) -> Option<Vec<Change>> {
        self.list.read_until_ms = Some(sent_ms);
        let updates = self.albums.read_until(sent_ms);
        let changes = self.regrouped(updates);
        self.list.update(changes, Vec::new)
    }

    fn regrouped(&self, updates: Vec<Update>) -> Vec<Change> {
        let set = |Update { index, part }| {
            let mut value = self.originals.convert(&self.items[index]);
            if let TimelineItem::Message(message) = &mut value {
                message.album = part;
            }
            ListChange::Set { index, value }
        };
        updates.into_iter().map(set).collect()
    }

    fn again(&mut self) -> Vec<Change> {
        match self.list.joined() {
            Some(items) => vec![ListChange::Reset(items)],
            None => self.whole(),
        }
    }

    fn whole(&mut self) -> Vec<Change> {
        let convert = |item: &Arc<SdkTimelineItem>| self.originals.convert(item);
        let mut items: Vec<TimelineItem> = self.items.iter().map(convert).collect();
        self.albums.rebuild(&mut items);
        self.list.restart(&items);
        vec![ListChange::Reset(items)]
    }
}

async fn read_until_known(read_until: &mut Option<oneshot::Receiver<u64>>) -> u64 {
    if let Some(receiver) = read_until {
        let answer = receiver.await;
        *read_until = None;
        if let Ok(sent_ms) = answer {
            return sent_ms;
        }
    }
    std::future::pending().await
}

async fn load_again(timeline: Arc<Timeline>) {
    for _ in 0..MAX_PAGES {
        if !matches!(timeline.paginate_backwards(PAGE_EVENTS).await, Ok(false)) {
            return;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    key: u64,
    part: Option<AlbumPart>,
    // Whether the list that is loaded again holds this row already.
    live: bool,
}

impl Place {
    fn of(item: &TimelineItem) -> Self {
        Self {
            key: key(item),
            part: match item {
                TimelineItem::Message(message) => message.album,
                _ => None,
            },
            live: true,
        }
    }
}

pub(crate) fn places(items: &[TimelineItem]) -> Vec<Place> {
    items.iter().map(Place::of).collect()
}

struct Rebuild {
    old: Vec<TimelineItem>,
    edge: Option<u64>,
    list: Vec<Row>,
    gap_until: Option<Instant>,
}

struct SteadyList {
    shown: Vec<Place>,
    rebuilding: Option<Rebuild>,
    read_until_ms: Option<u64>,
    shortened: bool,
    zone: TimeZone,
}

impl SteadyList {
    fn new(shown: Vec<Place>) -> Self {
        Self {
            shown,
            rebuilding: None,
            read_until_ms: None,
            shortened: false,
            zone: TimeZone::system(),
        }
    }

    fn restart(&mut self, items: &[TimelineItem]) {
        self.shown = places(items);
        self.rebuilding = None;
    }

    fn gap_until(&self) -> Option<Instant> {
        self.rebuilding.as_ref()?.gap_until
    }

    fn update(
        &mut self,
        mut changes: Vec<Change>,
        before: impl FnOnce() -> Vec<TimelineItem>,
    ) -> Option<Vec<Change>> {
        let emptied = changes.iter().rposition(|change| match change {
            ListChange::Clear => true,
            ListChange::Reset(items) => items.is_empty(),
            _ => false,
        });
        let emptied = emptied.filter(|_| match &self.rebuilding {
            Some(rebuild) => !rebuild.list.is_empty(),
            None => !self.shown.is_empty(),
        });
        if let Some(emptied) = emptied {
            let gap = self.rebuilding.as_ref();
            let gap = gap.and_then(|rebuild| Some((rebuild.edge, rebuild.gap_until?)));
            let old = self.joined().unwrap_or_else(before);
            let (edge, until) =
                gap.unwrap_or_else(|| (join::edge(&old), Instant::now() + LONGEST_GAP));
            changes.drain(..=emptied);
            self.shown.iter_mut().for_each(|place| place.live = false);
            self.rebuilding = Some(Rebuild {
                old,
                edge,
                list: Vec::new(),
                gap_until: Some(until),
            });
        }
        let Some(rebuild) = &mut self.rebuilding else {
            for change in &changes {
                change.map_ref(Place::of).apply(&mut self.shown)?;
            }
            return Some(changes);
        };
        for change in changes {
            change.map(Row::new).apply(&mut rebuild.list)?;
        }
        Some(self.show())
    }

    fn joined(&self) -> Option<Vec<TimelineItem>> {
        let rebuild = self.rebuilding.as_ref()?;
        let mut items = join(&rebuild.old, rebuild.edge, &rebuild.list, &self.zone).items;
        self.arrange(&mut items);
        Some(items)
    }

    fn show(&mut self) -> Vec<Change> {
        let Some(rebuild) = &mut self.rebuilding else {
            return Vec::new();
        };
        let joined = join(&rebuild.old, rebuild.edge, &rebuild.list, &self.zone);
        let waits = joined.items[..joined.kept]
            .iter()
            .filter(|item| is_anchor(key(item)))
            .count();
        if joined.closed {
            rebuild.gap_until = None;
        }
        let few = ANCHORS.min(rebuild.old.len() / ANCHOR_SHARE + 1);
        if waits == 0 || joined.closed && waits < few {
            return self.finish();
        }
        let fresh = fresh_rows(&mut rebuild.list, joined.items.len());
        self.change_to(joined.items, joined.kept, &fresh)
    }

    // Shows the new list alone, with all that came back by now.
    fn finish(&mut self) -> Vec<Change> {
        let Some(mut rebuild) = self.rebuilding.take() else {
            return Vec::new();
        };
        let length = rebuild.list.len();
        let fresh = fresh_rows(&mut rebuild.list, length);
        let items: Vec<TimelineItem> = rebuild.list.into_iter().map(|row| row.item).collect();
        self.shortened |= join::loses(&rebuild.old, &items);
        self.change_to(items, 0, &fresh)
    }

    fn change_to(
        &mut self,
        mut items: Vec<TimelineItem>,
        kept: usize,
        fresh: &[bool],
    ) -> Vec<Change> {
        self.arrange(&mut items);
        let mut wanted = places(&items);
        for place in &mut wanted[..kept] {
            place.live = false;
        }
        let keys = |places: &[Place]| places.iter().map(|place| place.key).collect::<Vec<u64>>();
        let changes = difference(
            &keys(&self.shown),
            &keys(&wanted),
            items,
            |before, index| {
                let (was, is) = (self.shown[before], wanted[index]);
                was.part != is.part || is.live && (!was.live || fresh[index])
            },
        );
        self.shown = wanted;
        changes
    }

    fn arrange(&self, items: &mut [TimelineItem]) {
        let mut albums = Albums::arrange(items);
        let updates = self.read_until_ms.map(|sent_ms| albums.read_until(sent_ms));
        for Update { index, part } in updates.into_iter().flatten() {
            if let TimelineItem::Message(message) = &mut items[index] {
                message.album = part;
            }
        }
    }
}

// Says which of the shown rows are new or changed. The list stands at their end.
fn fresh_rows(list: &mut [Row], shown: usize) -> Vec<bool> {
    let list = list.iter_mut().map(|row| std::mem::take(&mut row.fresh));
    let list: Vec<bool> = list.collect();
    let cut = list.len().saturating_sub(shown);
    let mut fresh = vec![false; shown.saturating_sub(list.len())];
    fresh.extend(&list[cut..]);
    fresh
}

#[cfg(test)]
mod tests;
