use std::{
    mem,
    sync::{
        Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const STILL_WANTED_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct Frame {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub degrees: u32,
}

#[derive(Default)]
struct Latest {
    frame: Frame,
    fresh: bool,
}

pub(super) struct Mailbox {
    latest: Mutex<Option<Latest>>,
    arrived: Condvar,
}

impl Mailbox {
    pub const fn new() -> Self {
        Self {
            latest: Mutex::new(None),
            arrived: Condvar::new(),
        }
    }

    pub fn put(
        &self,
        (width, height): (u32, u32),
        degrees: u32,
        length: usize,
        fill: impl FnOnce(&mut [u8]),
    ) {
        if width == 0 || height == 0 || width % 2 == 1 || height % 2 == 1 {
            return;
        }
        if let Some(latest) = self.latest().as_mut() {
            let mut pixels = mem::take(&mut latest.frame.pixels);
            pixels.resize(length, 0);
            fill(&mut pixels);
            latest.frame = Frame {
                pixels,
                width,
                height,
                degrees,
            };
            latest.fresh = true;
            self.arrived.notify_one();
        }
    }

    pub fn each_frame(
        &self,
        running: &AtomicBool,
        repeat_when_still: bool,
        mut handle: impl FnMut(&mut Frame),
    ) {
        *self.latest() = Some(Latest::default());
        let mut frame = Frame::default();
        while running.load(Ordering::Acquire) {
            let fresh = self.take(&mut frame);
            if fresh || (repeat_when_still && !frame.pixels.is_empty()) {
                handle(&mut frame);
            }
        }
        *self.latest() = None;
    }

    fn take(&self, frame: &mut Frame) -> bool {
        let waiting = |latest: &mut Option<Latest>| latest.as_ref().is_some_and(|l| !l.fresh);
        let (mut latest, _) = self
            .arrived
            .wait_timeout_while(self.latest(), STILL_WANTED_INTERVAL, waiting)
            .expect("frame lock");
        let Some(latest) = latest.as_mut().filter(|latest| latest.fresh) else {
            return false;
        };
        mem::swap(frame, &mut latest.frame);
        latest.fresh = false;
        true
    }

    fn latest(&self) -> MutexGuard<'_, Option<Latest>> {
        self.latest.lock().expect("frame lock")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_screen_repeats_its_last_frame() {
        static MAILBOX: Mailbox = Mailbox::new();
        let running = AtomicBool::new(true);
        let mut seen = Vec::new();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while MAILBOX.latest().is_none() {
                    std::thread::yield_now();
                }
                MAILBOX.put((4, 2), 90, 1, |pixels| pixels[0] = 7);
            });
            MAILBOX.each_frame(&running, true, |frame| {
                seen.push((frame.width, frame.height, frame.degrees, frame.pixels[0]));
                running.store(seen.len() < 2, Ordering::Release);
            });
        });
        assert_eq!(seen, [(4, 2, 90, 7); 2]);
    }
}
