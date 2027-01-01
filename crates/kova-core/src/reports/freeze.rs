use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use kova_platform::time::{Instant, sleep, timeout_at};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use super::{ALLOWED, Crash, Level, REPORTS_CRASHES, report_now};
use crate::Event;

const LONGEST_PAUSE: Duration = Duration::from_secs(10);
const SECOND_LOOK: Duration = Duration::from_secs(2);

#[derive(Clone, Default)]
pub struct Handled(Arc<AtomicU64>);

impl Handled {
    pub fn one_more(&self) {
        self.0.fetch_add(1, Ordering::Release);
    }

    fn count(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }
}

struct Progress {
    sent: u64,
    handled: u64,
    since: Instant,
    reported: bool,
}

impl Progress {
    fn deadline(&mut self, handled: u64) -> Option<Instant> {
        if handled != self.handled {
            self.handled = handled;
            self.since = Instant::now();
            self.reported = false;
        }
        (self.sent > handled && !self.reported).then(|| self.since + LONGEST_PAUSE)
    }

    fn sent_one(&mut self) {
        if self.sent == self.handled {
            self.since = Instant::now();
        }
        self.sent += 1;
    }
}

pub fn watch_for_freezes(
    mut events: UnboundedReceiver<Event>,
) -> (
    UnboundedReceiver<Event>,
    Handled,
    impl Future<Output = ()> + matrix_sdk::SendOutsideWasm,
) {
    let (forward, forwarded) = mpsc::unbounded_channel();
    let handled = Handled::default();
    let seen = handled.clone();
    let watching = async move {
        let mut progress = Progress {
            sent: 0,
            handled: 0,
            since: Instant::now(),
            reported: false,
        };
        loop {
            let next = match progress.deadline(seen.count()) {
                Some(deadline) if deadline <= Instant::now() => {
                    let before = seen.count();
                    sleep(SECOND_LOOK).await;
                    if seen.count() == before {
                        progress.reported = true;
                        report_freeze();
                    }
                    continue;
                }
                Some(deadline) => timeout_at(deadline, events.recv()).await,
                None => Ok(events.recv().await),
            };
            match next {
                Ok(Some(event)) => {
                    progress.deadline(seen.count());
                    progress.sent_one();
                    if forward.send(event).is_err() {
                        return;
                    }
                }
                Ok(None) => return,
                Err(_) => {}
            }
        }
    };
    (forwarded, handled, watching)
}

fn report_freeze() {
    if !REPORTS_CRASHES {
        eprintln!("the app did not respond for {LONGEST_PAUSE:?}");
    } else if ALLOWED.load(Ordering::Relaxed) {
        kova_platform::task::spawn(report_now(
            Crash {
                kind: "freeze".into(),
                message: String::new(),
                frames: Vec::new(),
            },
            Level::Error,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_events_that_wait_too_long_count_as_a_freeze() {
        let start = Instant::now();
        let mut progress = Progress {
            sent: 0,
            handled: 0,
            since: start,
            reported: false,
        };
        assert_eq!(progress.deadline(0), None);
        progress.sent_one();
        let first = progress.deadline(0);
        assert!(first.is_some());
        progress.sent_one();
        assert_eq!(progress.deadline(0), first);
        assert!(progress.deadline(1) > first);
        assert_eq!(progress.deadline(2), None);
        progress.sent_one();
        progress.reported = true;
        assert_eq!(progress.deadline(2), None);
    }
}
