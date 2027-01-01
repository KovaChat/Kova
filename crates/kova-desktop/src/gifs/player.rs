use kova_platform::clock::Instant;
use std::{
    sync::Arc,
    sync::atomic::{AtomicUsize, Ordering},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::Duration,
};

use gpui::RenderImage;
use image::Frame;

use super::decode::each_frame;

const FRAMES_AHEAD: usize = 3;
const MAX_KEPT_BYTES: usize = 96 * 1024 * 1024;
const LONGEST_CATCH_UP: Duration = Duration::from_millis(250);
const WAIT_FOR_FRAME: Duration = Duration::from_millis(10);
const THREAD_NAME: &str = "gif preview";

static KEPT_BYTES: AtomicUsize = AtomicUsize::new(0);

type TimedFrame = (Arc<RenderImage>, Duration);

struct Kept {
    frames: Vec<TimedFrame>,
    bytes: Arc<AtomicUsize>,
}

impl Kept {
    fn new(bytes: Arc<AtomicUsize>) -> Self {
        Self {
            frames: Vec::new(),
            bytes,
        }
    }

    fn with(mut self, frame: TimedFrame) -> Option<Self> {
        let bytes = frame.0.as_bytes(0).map_or(0, <[u8]>::len);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
        let all = KEPT_BYTES.fetch_add(bytes, Ordering::Relaxed) + bytes;
        self.frames.push(frame);
        (all <= MAX_KEPT_BYTES).then_some(self)
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        KEPT_BYTES.fetch_sub(self.bytes.swap(0, Ordering::Relaxed), Ordering::Relaxed);
    }
}

pub struct Player {
    shown: Arc<RenderImage>,
    due: Instant,
    frames: Receiver<TimedFrame>,
    pub(super) compressed_bytes: usize,
    kept_bytes: Arc<AtomicUsize>,
}

impl Player {
    pub fn start(gif: Arc<[u8]>, width: u32) -> Option<Self> {
        let (sender, frames) = mpsc::sync_channel(FRAMES_AHEAD);
        let compressed_bytes = gif.len();
        let kept_bytes = Arc::new(AtomicUsize::new(0));
        let keeping = kept_bytes.clone();
        thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || decode_in_a_loop(&gif, width, &sender, &keeping))
            .ok()?;
        let (shown, delay) = frames.recv().ok()?;
        Some(Self {
            shown,
            due: Instant::now() + delay,
            frames,
            compressed_bytes,
            kept_bytes,
        })
    }

    pub fn bytes(&self) -> usize {
        self.compressed_bytes + self.kept_bytes.load(Ordering::Relaxed)
    }

    pub fn shown(&self) -> Arc<RenderImage> {
        self.shown.clone()
    }

    pub fn advance(&mut self, now: Instant) -> Option<Instant> {
        if now.saturating_duration_since(self.due) > LONGEST_CATCH_UP {
            self.due = now;
        }
        while self.due <= now {
            match self.frames.try_recv() {
                Ok((image, delay)) => {
                    self.shown = image;
                    self.due += delay;
                }
                Err(TryRecvError::Empty) => return Some(now + WAIT_FOR_FRAME),
                Err(TryRecvError::Disconnected) => return None,
            }
        }
        Some(self.due)
    }
}

fn decode_in_a_loop(
    gif: &[u8],
    width: u32,
    sender: &SyncSender<TimedFrame>,
    kept_bytes: &Arc<AtomicUsize>,
) {
    loop {
        let mut kept = Some(Kept::new(kept_bytes.clone()));
        let mut count = 0;
        let mut wanted = true;
        each_frame(gif, width, |image, delay_ms| {
            count += 1;
            let image = Arc::new(RenderImage::new([Frame::new(image)]));
            let frame = (image, Duration::from_millis(delay_ms.into()));
            kept = kept.take().and_then(|kept| kept.with(frame.clone()));
            wanted = sender.send(frame).is_ok();
            wanted
        });
        if !wanted || count < 2 {
            return;
        }
        if let Some(kept) = &kept {
            while kept
                .frames
                .iter()
                .all(|frame| sender.send(frame.clone()).is_ok())
            {}
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Delay, RgbaImage, codecs::gif::GifEncoder};

    const DELAY_MS: u32 = 50;

    fn gif(frames: u32) -> Arc<[u8]> {
        let mut bytes = Vec::new();
        let mut encoder = GifEncoder::new(&mut bytes);
        for shade in 0..frames {
            let image = RgbaImage::from_pixel(8, 8, image::Rgba([shade as u8 * 40, 0, 0, 255]));
            let delay = Delay::from_numer_denom_ms(DELAY_MS, 1);
            encoder
                .encode_frame(Frame::from_parts(image, 0, 0, delay))
                .unwrap();
        }
        drop(encoder);
        bytes.into()
    }

    fn assert_repeats() {
        let mut player = Player::start(gif(5), 8).unwrap();
        let mut shades = Vec::new();
        for _ in 0..15 {
            shades.push(player.shown().as_bytes(0).unwrap()[2]);
            let due = player.due;
            assert_eq!(player.advance(due - Duration::from_millis(1)), Some(due));
            let delay = Duration::from_millis(DELAY_MS.into());
            while player.advance(due) != Some(due + delay) {
                thread::yield_now();
            }
        }
        assert_eq!(shades, [0, 40, 80, 120, 160].repeat(3));
    }

    #[test]
    fn every_frame_is_shown_for_its_delay_and_the_gif_repeats() {
        assert_repeats();
        KEPT_BYTES.fetch_add(MAX_KEPT_BYTES, Ordering::Relaxed);
        assert_repeats();
        KEPT_BYTES.fetch_sub(MAX_KEPT_BYTES, Ordering::Relaxed);
    }

    #[test]
    fn a_still_picture_never_asks_for_another_frame() {
        let mut player = Player::start(gif(1), 8).unwrap();
        while player.advance(player.due).is_some() {
            thread::yield_now();
        }
        assert!(Player::start(b"not a picture".as_slice().into(), 8).is_none());
    }
}
