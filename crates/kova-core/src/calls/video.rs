#[cfg_attr(target_family = "wasm", path = "video/web.rs")]
#[cfg_attr(not(target_family = "wasm"), path = "video/native.rs")]
mod drawing;

use std::{
    fmt, mem,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

#[cfg(not(target_family = "wasm"))]
use futures_util::StreamExt;
use kova_platform::{task::JoinHandle, time::Instant};
use livekit::webrtc::video_stream::native::NativeVideoStream;
use tokio::sync::Notify;

use super::share::scaled_size;

const BYTES_PER_PIXEL: usize = 4;
const LARGE_DISPLAY_PIXELS: u64 = 1280 * 720;
const SMALL_DISPLAY_INTERVAL: Duration = Duration::from_micros(1_000_000 / 30);
const LARGE_DISPLAY_INTERVAL: Duration = Duration::from_micros(1_000_000 / 60);
const SIZE_BITS: u32 = 32;
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Default)]
struct FrameSlot {
    frame: Mutex<Option<VideoFrame>>,
    spare: Mutex<Vec<u8>>,
    ready: Notify,
    closed: AtomicBool,
    paused: AtomicBool,
    display: AtomicU64,
}

#[derive(Clone)]
pub(crate) struct VideoOwner {
    pub device: Arc<str>,
    pub user_id: Arc<str>,
    pub name: Arc<str>,
}

#[derive(Clone)]
pub struct VideoFeed {
    pub id: Arc<str>,
    pub device: Arc<str>,
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub screen: bool,
    pub own: bool,
    slot: Arc<FrameSlot>,
}

impl fmt::Debug for VideoFeed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VideoFeed")
            .field("id", &self.id)
            .field("user_id", &self.user_id)
            .field("screen", &self.screen)
            .field("own", &self.own)
            .finish()
    }
}

impl PartialEq for VideoFeed {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
}

impl VideoFeed {
    pub(crate) fn new(id: Arc<str>, owner: VideoOwner, screen: bool, own: bool) -> Self {
        Self {
            id,
            device: owner.device,
            user_id: owner.user_id,
            name: owner.name,
            screen,
            own,
            slot: Arc::default(),
        }
    }

    pub async fn next_frame(&self) -> Option<VideoFrame> {
        loop {
            if let Some(frame) = self.lock().take() {
                return Some(frame);
            }
            if self.slot.closed.load(Ordering::Acquire) {
                return None;
            }
            self.slot.ready.notified().await;
        }
    }

    pub(crate) fn publish(&self, width: u32, height: u32, fill: impl FnOnce(&mut [u8], u32)) {
        if self.slot.paused.load(Ordering::Acquire) {
            return;
        }
        let length = width as usize * height as usize * BYTES_PER_PIXEL;
        let mut pixels = self
            .lock()
            .take()
            .map(|dropped| dropped.pixels)
            .unwrap_or_else(|| mem::take(&mut *self.spare()));
        pixels.resize(length, 0);
        fill(&mut pixels, width * BYTES_PER_PIXEL as u32);
        *self.lock() = Some(VideoFrame {
            width,
            height,
            pixels,
        });
        self.slot.ready.notify_one();
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn recycle(&self, pixels: Vec<u8>) {
        *self.spare() = pixels;
    }

    fn spare(&self) -> std::sync::MutexGuard<'_, Vec<u8>> {
        self.slot.spare.lock().expect("spare buffer lock")
    }

    pub fn set_display_size(&self, width: u32, height: u32) {
        let packed = (u64::from(width) << SIZE_BITS) | u64::from(height);
        self.slot.display.store(packed, Ordering::Release);
    }

    fn take_display_size(&self) -> Option<(u32, u32)> {
        let packed = self.slot.display.swap(0, Ordering::AcqRel);
        let size = ((packed >> SIZE_BITS) as u32, packed as u32);
        (size.0 > 0 && size.1 > 0).then_some(size)
    }

    fn has_unread_frame(&self) -> bool {
        self.lock().is_some()
    }

    pub(crate) fn set_paused(&self, paused: bool) {
        self.slot.paused.store(paused, Ordering::Release);
    }

    pub(crate) fn close(&self) {
        self.slot.closed.store(true, Ordering::Release);
        self.slot.ready.notify_one();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<VideoFrame>> {
        self.slot
            .frame
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub(crate) struct ShownVideo {
    pub feed: VideoFeed,
    task: JoinHandle<()>,
}

impl ShownVideo {
    pub fn start(
        stream: NativeVideoStream,
        feed: VideoFeed,
        shown: bool,
        resized: impl FnMut(u32, u32) + Send + 'static,
    ) -> Self {
        feed.set_paused(!shown);
        #[cfg(any(target_os = "android", target_os = "ios"))]
        super::phone::offer(feed.clone());
        Self {
            task: kova_platform::task::spawn(forward(stream, feed.clone(), resized)),
            feed,
        }
    }
}

impl Drop for ShownVideo {
    fn drop(&mut self) {
        self.task.abort();
        self.feed.close();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        super::phone::withdraw(&self.feed);
    }
}

async fn forward(
    mut stream: NativeVideoStream,
    feed: VideoFeed,
    mut resized: impl FnMut(u32, u32),
) {
    let mut shown: Option<Instant> = None;
    let mut requested = None;
    while let Some(frame) = stream.next().await {
        let now = Instant::now();
        let too_soon = shown
            .zip(requested)
            .is_some_and(|(shown, display)| is_too_soon(now - shown, display));
        if too_soon || feed.has_unread_frame() {
            continue;
        }
        let Some(display) = feed.take_display_size() else {
            continue;
        };
        if requested != Some(display) {
            requested = Some(display);
            resized(display.0, display.1);
        }
        shown = Some(now);
        drawing::draw(&stream, &frame, display, &feed);
    }
    feed.close();
}

fn is_too_soon(passed: Duration, display: (u32, u32)) -> bool {
    passed < frame_interval(display) * 3 / 4
}

fn frame_interval((width, height): (u32, u32)) -> Duration {
    if u64::from(width) * u64::from(height) >= LARGE_DISPLAY_PIXELS {
        LARGE_DISPLAY_INTERVAL
    } else {
        SMALL_DISPLAY_INTERVAL
    }
}

fn fit((width, height): (u32, u32), (max_width, max_height): (u32, u32)) -> (u32, u32) {
    let height_for_width =
        (u64::from(height) * u64::from(max_width) / u64::from(width.max(1))) as u32;
    scaled_size(width, height, Some(max_height.min(height_for_width)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_fit_the_tile_and_small_tiles_get_fewer_updates() {
        assert_eq!(fit((2880, 1800), (640, 480)), (640, 400));
        assert_eq!(fit((2880, 1800), (1000, 300)), (480, 300));
        assert_eq!(fit((640, 480), (1920, 1080)), (640, 480));
        assert_eq!(frame_interval((640, 360)), SMALL_DISPLAY_INTERVAL);
        assert_eq!(frame_interval((1920, 1080)), LARGE_DISPLAY_INTERVAL);
    }

    #[test]
    fn frames_that_come_a_little_early_are_shown() {
        let (small, large) = ((640, 360), (1920, 1080));
        assert!(!is_too_soon(Duration::from_millis(33), small));
        assert!(!is_too_soon(Duration::from_millis(28), small));
        assert!(is_too_soon(Duration::from_millis(17), small));
        assert!(!is_too_soon(Duration::from_millis(16), large));
        assert!(is_too_soon(Duration::from_millis(8), large));
    }

    #[tokio::test]
    async fn unread_frames_are_replaced_and_their_buffer_reused() {
        let feed = VideoFeed::new(
            "track".into(),
            VideoOwner {
                device: "device".into(),
                user_id: "@bob:localhost".into(),
                name: "Bob".into(),
            },
            false,
            false,
        );
        feed.publish(2, 1, |bgra, stride| {
            assert_eq!(stride, 8);
            bgra.fill(1);
        });
        let first = feed.lock().as_ref().map(|frame| frame.pixels.as_ptr());
        feed.publish(2, 1, |bgra, _| bgra.fill(2));
        let frame = feed.next_frame().await.unwrap();
        assert_eq!(Some(frame.pixels.as_ptr()), first);
        assert_eq!(frame.pixels, vec![2; 8]);
        feed.set_paused(true);
        feed.publish(2, 1, |_, _| panic!("paused feeds skip conversion"));
        feed.close();
        assert!(feed.next_frame().await.is_none());
    }
}
