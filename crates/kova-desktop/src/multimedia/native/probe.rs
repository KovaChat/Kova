use std::path::{Path, PathBuf};

use gpui::{App, Task};
use gstreamer::{self as gst, prelude::*};
use gstreamer_app::AppSink;
use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};
use kova_core::{MediaDetails, VideoThumbnail};

use super::playback::{packed_rows, sample_size};

const THUMBNAIL_WIDTH: i32 = 800;
const THUMBNAIL_HEIGHT: i32 = 600;
const RGB_BYTES_PER_PIXEL: usize = 3;
const JPEG_QUALITY: u8 = 80;
const PREROLL_TIMEOUT_SECONDS: u64 = 10;

pub fn probe_video(path: PathBuf, cx: &App) -> Task<Option<MediaDetails>> {
    cx.background_executor().spawn(async move { probe(&path) })
}

fn probe(path: &Path) -> Option<MediaDetails> {
    super::init()?;
    let uri = gst::glib::filename_to_uri(path, None).ok()?;
    let sink = AppSink::builder()
        .caps(
            &gst::Caps::builder("video/x-raw")
                .field("format", "RGB")
                .field("width", gst::IntRange::new(1, THUMBNAIL_WIDTH))
                .field("height", gst::IntRange::new(1, THUMBNAIL_HEIGHT))
                .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
                .build(),
        )
        .build();
    let silent = gst::ElementFactory::make("fakesink").build().ok()?;
    let playbin = gst::ElementFactory::make("playbin")
        .property("uri", uri.as_str())
        .property("video-sink", &sink)
        .property("audio-sink", &silent)
        .build()
        .ok()?;
    let details = preroll(&playbin, &sink);
    let _ = playbin.set_state(gst::State::Null);
    details
}

fn preroll(playbin: &gst::Element, sink: &AppSink) -> Option<MediaDetails> {
    playbin.set_state(gst::State::Paused).ok()?;
    let (result, _, _) = playbin.state(gst::ClockTime::from_seconds(PREROLL_TIMEOUT_SECONDS));
    result.ok()?;
    let duration_ms = playbin
        .query_duration::<gst::ClockTime>()
        .map_or(0, gst::ClockTime::mseconds);
    let (width, height) = native_size(playbin)?;
    let thumbnail = sink
        .pull_preroll()
        .ok()
        .and_then(|sample| thumbnail(&sample));
    Some(MediaDetails::Video {
        width,
        height,
        duration_ms,
        thumbnail,
    })
}

fn native_size(playbin: &gst::Element) -> Option<(u32, u32)> {
    let pad = playbin.emit_by_name::<Option<gst::Pad>>("get-video-pad", &[&0i32])?;
    let caps = pad.current_caps()?;
    let structure = caps.structure(0)?;
    let width = u32::try_from(structure.get::<i32>("width").ok()?).ok()?;
    let height = u32::try_from(structure.get::<i32>("height").ok()?).ok()?;
    let (numerator, denominator) = structure
        .get::<gst::Fraction>("pixel-aspect-ratio")
        .map_or((1, 1), |ratio| (ratio.numer(), ratio.denom()));
    let scaled = u64::from(width) * u64::try_from(numerator).ok()?
        / u64::try_from(denominator).ok().filter(|value| *value > 0)?;
    Some((u32::try_from(scaled).ok()?, height))
}

fn thumbnail(sample: &gst::Sample) -> Option<VideoThumbnail> {
    let (width, height) = sample_size(sample)?;
    let rgb = packed_rows(sample.buffer()?, width, height, RGB_BYTES_PER_PIXEL)?;
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .write_image(&rgb, width, height, ExtendedColorType::Rgb8)
        .ok()?;
    Some(VideoThumbnail {
        jpeg,
        width,
        height,
    })
}
