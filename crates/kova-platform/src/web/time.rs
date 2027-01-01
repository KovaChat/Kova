pub use std::time::Duration;
use std::{
    error, fmt,
    future::Future,
    pin::{Pin, pin},
    task::{Context, Poll},
};

use futures_util::future::{Either, select};
use gloo_timers::future::TimeoutFuture;
pub use web_time::Instant;

// A browser timer that is set for longer fires at once.
const LONGEST_TIMER_MS: u32 = i32::MAX as u32;

#[derive(Debug, PartialEq, Eq)]
pub struct Elapsed;

impl fmt::Display for Elapsed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the time is over")
    }
}

impl error::Error for Elapsed {}

fn timer(until: Option<Instant>) -> TimeoutFuture {
    let left = until.map(|until| until.saturating_duration_since(Instant::now()));
    let wait = left
        .and_then(|left| u32::try_from(left.as_nanos().div_ceil(1_000_000)).ok())
        .unwrap_or(LONGEST_TIMER_MS);
    TimeoutFuture::new(wait.min(LONGEST_TIMER_MS))
}

/// Waits until a moment, or forever without one.
#[derive(Debug)]
pub struct Sleep {
    until: Option<Instant>,
    timer: TimeoutFuture,
}

impl Sleep {
    fn new(until: Option<Instant>) -> Self {
        Self {
            until,
            timer: timer(until),
        }
    }

    pub fn reset(self: Pin<&mut Self>, until: Instant) {
        *self.get_mut() = Self::new(Some(until));
    }
}

impl Future for Sleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        while Pin::new(&mut self.timer).poll(context).is_ready() {
            if self.until.is_some_and(|until| Instant::now() >= until) {
                return Poll::Ready(());
            }
            self.timer = timer(self.until);
        }
        Poll::Pending
    }
}

pub fn sleep(duration: Duration) -> Sleep {
    Sleep::new(Instant::now().checked_add(duration))
}

pub fn sleep_until(until: Instant) -> Sleep {
    Sleep::new(Some(until))
}

pub async fn timeout<F: IntoFuture>(patience: Duration, work: F) -> Result<F::Output, Elapsed> {
    match select(pin!(work.into_future()), pin!(sleep(patience))).await {
        Either::Left((result, _)) => Ok(result),
        Either::Right(_) => Err(Elapsed),
    }
}

pub async fn timeout_at<F: IntoFuture>(until: Instant, work: F) -> Result<F::Output, Elapsed> {
    timeout(until.saturating_duration_since(Instant::now()), work).await
}

pub struct Interval {
    next: Instant,
    period: Duration,
}

pub fn interval(period: Duration) -> Interval {
    Interval {
        next: Instant::now(),
        period,
    }
}

impl Interval {
    pub async fn tick(&mut self) -> Instant {
        sleep_until(self.next).await;
        let ticked = self.next;
        self.next += self.period;
        ticked
    }
}
