use std::{
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSink, AppSinkCallbacks};
use tokio::sync::Notify;

const BYTES_PER_PIXEL: usize = 4;
const MIN_FRAME_SIDE: u32 = 2;

pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub position_ms: Option<u64>,
}

#[derive(Default)]
pub struct Update {
    pub frame: Option<VideoFrame>,
    pub ended: bool,
    pub failed: bool,
}

#[derive(Default)]
struct Shared {
    update: Mutex<Update>,
    ready: Notify,
    moving_to_start: AtomicBool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Update> {
        self.update
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn publish(&self, change: impl FnOnce(&mut Update)) {
        change(&mut self.lock());
        self.ready.notify_one();
    }
}

#[derive(Clone)]
pub struct Updates(Arc<Shared>);

impl Updates {
    pub async fn next(&self) -> Update {
        self.0.ready.notified().await;
        std::mem::take(&mut *self.0.lock())
    }
}

pub struct Playback {
    playbin: gst::Element,
    sink: AppSink,
    shared: Arc<Shared>,
}

impl Playback {
    pub fn start(path: &Path, max_size: (u32, u32), position_ms: u64) -> Option<Self> {
        super::init()?;
        let uri = gst::glib::filename_to_uri(path, None).ok()?;
        let playbin = gst::ElementFactory::make("playbin")
            .property("uri", uri.as_str())
            .build()
            .ok()?;
        let shared = Arc::new(Shared {
            moving_to_start: (position_ms > 0).into(),
            ..Shared::default()
        });
        let sink = AppSink::builder()
            .caps(&frame_caps(max_size))
            .max_buffers(1)
            .drop(true)
            .callbacks(sink_callbacks(&shared))
            .build();
        playbin.set_property("video-sink", &sink);
        let bus = playbin.bus()?;
        let bus_shared = shared.clone();
        let start = playbin.downgrade();
        bus.set_sync_handler(move |_, message| {
            match message.view() {
                gst::MessageView::Eos(_) => bus_shared.publish(|update| update.ended = true),
                gst::MessageView::AsyncDone(_) => {
                    if bus_shared.moving_to_start.swap(false, Ordering::AcqRel)
                        && let Some(playbin) = start.upgrade()
                    {
                        playbin.call_async(move |playbin| {
                            seek(playbin, position_ms);
                            let _ = playbin.set_state(gst::State::Playing);
                        });
                    }
                }
                gst::MessageView::Error(_) => bus_shared.publish(|update| update.failed = true),
                _ => {}
            }
            gst::BusSyncReply::Drop
        });
        let state = if position_ms > 0 {
            gst::State::Paused
        } else {
            gst::State::Playing
        };
        playbin.set_state(state).ok()?;
        Some(Self {
            playbin,
            sink,
            shared,
        })
    }

    pub fn updates(&self) -> Updates {
        Updates(self.shared.clone())
    }

    pub fn set_playing(&self, playing: bool) {
        let state = if playing {
            gst::State::Playing
        } else {
            gst::State::Paused
        };
        let _ = self.playbin.set_state(state);
        self.shared.ready.notify_one();
    }

    pub fn position_ms(&self) -> Option<u64> {
        self.playbin
            .query_position::<gst::ClockTime>()
            .map(gst::ClockTime::mseconds)
    }

    pub fn seek(&self, position_ms: u64) {
        seek(&self.playbin, position_ms);
    }

    pub fn set_muted(&self, muted: bool) {
        self.playbin.set_property("mute", muted);
    }

    pub fn set_volume(&self, level: f32) {
        self.playbin
            .set_property("volume", f64::from(level.clamp(0.0, 1.0)).powi(3));
    }

    pub fn set_max_size(&self, max_size: (u32, u32)) {
        self.sink.set_caps(Some(&frame_caps(max_size)));
        self.sink.send_event(gst::event::Reconfigure::new());
    }

    pub fn duration_ms(&self) -> Option<u64> {
        self.playbin
            .query_duration::<gst::ClockTime>()
            .map(gst::ClockTime::mseconds)
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        let _ = self.playbin.set_state(gst::State::Null);
    }
}

fn seek(playbin: &gst::Element, position_ms: u64) {
    let _ = playbin.seek_simple(
        gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
        gst::ClockTime::from_mseconds(position_ms),
    );
}

fn frame_caps((width, height): (u32, u32)) -> gst::Caps {
    let max = |value: u32| i32::try_from(value.max(MIN_FRAME_SIDE)).unwrap_or(i32::MAX);
    gst::Caps::builder("video/x-raw")
        .field("format", "BGRA")
        .field("width", gst::IntRange::new(1, max(width)))
        .field("height", gst::IntRange::new(1, max(height)))
        .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
        .build()
}

fn sink_callbacks(shared: &Arc<Shared>) -> AppSinkCallbacks {
    let preroll_shared = shared.clone();
    let sample_shared = shared.clone();
    AppSinkCallbacks::builder()
        .new_preroll(move |sink| {
            let sample = sink.pull_preroll().map_err(|_| gst::FlowError::Eos)?;
            publish_sample(&sample, &preroll_shared)
        })
        .new_sample(move |sink| {
            let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
            publish_sample(&sample, &sample_shared)
        })
        .build()
}

fn publish_sample(
    sample: &gst::Sample,
    shared: &Shared,
) -> Result<gst::FlowSuccess, gst::FlowError> {
    if shared.moving_to_start.load(Ordering::Acquire) {
        return Ok(gst::FlowSuccess::Ok);
    }
    let frame = frame(sample).ok_or(gst::FlowError::Error)?;
    shared.publish(|update| update.frame = Some(frame));
    Ok(gst::FlowSuccess::Ok)
}

fn frame(sample: &gst::Sample) -> Option<VideoFrame> {
    let (width, height) = sample_size(sample)?;
    let buffer = sample.buffer()?;
    Some(VideoFrame {
        width,
        height,
        bgra: packed_rows(buffer, width, height, BYTES_PER_PIXEL)?,
        position_ms: buffer.pts().map(gst::ClockTime::mseconds),
    })
}

pub(super) fn sample_size(sample: &gst::Sample) -> Option<(u32, u32)> {
    let structure = sample.caps()?.structure(0)?;
    Some((
        u32::try_from(structure.get::<i32>("width").ok()?).ok()?,
        u32::try_from(structure.get::<i32>("height").ok()?).ok()?,
    ))
}

pub(super) fn packed_rows(
    buffer: &gst::BufferRef,
    width: u32,
    height: u32,
    bytes_per_pixel: usize,
) -> Option<Vec<u8>> {
    let map = buffer.map_readable().ok()?;
    let row = width as usize * bytes_per_pixel;
    let stride = map.len().checked_div(height as usize)?;
    if row == 0 || stride < row {
        return None;
    }
    let mut packed = Vec::with_capacity(row * height as usize);
    for line in map.chunks(stride).take(height as usize) {
        packed.extend_from_slice(line.get(..row)?);
    }
    Some(packed)
}
