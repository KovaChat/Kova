use std::sync::{Arc, Mutex, MutexGuard};

use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSink, AppSinkCallbacks};

const INPUT: &str = "input";
const PIPELINE: &str = "audioconvert name=input ! audioresample \
    ! audio/x-raw,format=S16LE,channels=1,rate=48000 ! tee name=split \
    split. ! queue ! opusenc bitrate=32000 ! oggmux ! appsink name=encoded sync=false \
    split. ! queue ! appsink name=levels sync=false";
const SAMPLE_RATE: u64 = 48_000;
const LEVEL_WINDOW_SAMPLES: usize = 4_800;
const WAVEFORM_POINTS: usize = 64;
const FULL_SCALE: f32 = 32_768.0;
const BYTES_PER_SAMPLE: usize = 2;
const MILLIS_PER_SECOND: u64 = 1000;
const STOP_TIMEOUT_SECONDS: u64 = 5;
const DEFAULT_SOURCE: &str = "autoaudiosrc";
pub const MAX_LENGTH_MS: u64 = 30 * 60 * MILLIS_PER_SECOND;

#[cfg(target_os = "windows")]
const CHOSEN_SOURCE: (&str, &str) = ("wasapi2src", "device");
#[cfg(target_os = "macos")]
const CHOSEN_SOURCE: (&str, &str) = ("osxaudiosrc", "unique-id");
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const CHOSEN_SOURCE: (&str, &str) = ("pulsesrc", "device");

#[derive(Default)]
struct Recording {
    encoded: Vec<u8>,
    levels: Vec<f32>,
    window_peak: f32,
    window_samples: usize,
    samples: u64,
}

pub struct VoiceClip {
    pub ogg: Vec<u8>,
    pub duration_ms: u64,
    pub waveform: Vec<f32>,
}

pub struct Recorder {
    pipeline: gst::Element,
    recording: Arc<Mutex<Recording>>,
}

impl Recorder {
    pub fn start(microphone: Option<&str>) -> Option<Self> {
        super::init()?;
        let pipeline = gst::parse::launch(PIPELINE).ok()?;
        let bin = pipeline.clone().downcast::<gst::Bin>().ok()?;
        let source = microphone
            .and_then(chosen_source)
            .or_else(|| gst::ElementFactory::make(DEFAULT_SOURCE).build().ok())?;
        bin.add(&source).ok()?;
        source.link(&bin.by_name(INPUT)?).ok()?;
        let recording = Arc::new(Mutex::new(Recording::default()));
        let sink = |name: &str| bin.by_name(name)?.downcast::<AppSink>().ok();
        let (encoded, levels) = (sink("encoded")?, sink("levels")?);
        let encoded_recording = recording.clone();
        encoded.set_callbacks(
            AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
                    let map = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
                    lock(&encoded_recording).encoded.extend_from_slice(&map);
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        let levels_recording = recording.clone();
        levels.set_callbacks(
            AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
                    let map = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
                    lock(&levels_recording).measure(&map);
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        pipeline.set_state(gst::State::Playing).ok()?;
        Some(Self {
            pipeline,
            recording,
        })
    }

    pub fn elapsed_ms(&self) -> u64 {
        lock(&self.recording).duration_ms()
    }

    pub fn pause(&self) {
        let _ = self.pipeline.set_state(gst::State::Paused);
    }

    pub fn finish(self) -> Option<VoiceClip> {
        self.pipeline.set_state(gst::State::Playing).ok()?;
        self.pipeline.send_event(gst::event::Eos::new());
        if let Some(bus) = self.pipeline.bus() {
            let _ = bus.timed_pop_filtered(
                gst::ClockTime::from_seconds(STOP_TIMEOUT_SECONDS),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            );
        }
        let _ = self.pipeline.set_state(gst::State::Null);
        let recording = std::mem::take(&mut *lock(&self.recording));
        if recording.samples == 0 || recording.encoded.is_empty() {
            return None;
        }
        Some(VoiceClip {
            duration_ms: recording.duration_ms(),
            waveform: waveform(&recording.levels, WAVEFORM_POINTS),
            ogg: recording.encoded,
        })
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

impl Recording {
    fn duration_ms(&self) -> u64 {
        self.samples * MILLIS_PER_SECOND / SAMPLE_RATE
    }

    fn measure(&mut self, bytes: &[u8]) {
        for sample in bytes.as_chunks::<BYTES_PER_SAMPLE>().0 {
            let value = f32::from(i16::from_le_bytes(*sample)).abs() / FULL_SCALE;
            self.window_peak = self.window_peak.max(value);
            self.window_samples += 1;
            self.samples += 1;
            if self.window_samples == LEVEL_WINDOW_SAMPLES {
                self.levels.push(self.window_peak);
                self.window_peak = 0.0;
                self.window_samples = 0;
            }
        }
    }
}

fn chosen_source(microphone: &str) -> Option<gst::Element> {
    let (element, property) = CHOSEN_SOURCE;
    let (_, device) = microphone.split_once(':')?;
    let source = gst::ElementFactory::make(element).build().ok()?;
    source.find_property(property)?;
    source.set_property(property, device);
    Some(source)
}

fn lock(recording: &Mutex<Recording>) -> MutexGuard<'_, Recording> {
    recording
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn waveform(levels: &[f32], points: usize) -> Vec<f32> {
    if levels.is_empty() {
        return Vec::new();
    }
    let buckets: Vec<f32> = (0..points.min(levels.len()))
        .map(|bucket| {
            let start = bucket * levels.len() / points.min(levels.len());
            let end = ((bucket + 1) * levels.len() / points.min(levels.len())).max(start + 1);
            levels[start..end].iter().copied().fold(0.0, f32::max)
        })
        .collect();
    let loudest = buckets.iter().copied().fold(0.0, f32::max);
    if loudest <= 0.0 {
        return buckets;
    }
    buckets.into_iter().map(|level| level / loudest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waveform_keeps_bucket_peaks_and_normalizes_to_the_loudest() {
        assert_eq!(waveform(&[0.1, 0.2, 0.4, 0.2], 2), vec![0.5, 1.0]);
        assert_eq!(waveform(&[0.2, 0.1], 8), vec![1.0, 0.5]);
        assert!(waveform(&[], 8).is_empty());
    }

    #[test]
    fn levels_take_the_peak_of_each_window() {
        let mut recording = Recording::default();
        let loud = i16::MAX.to_le_bytes();
        let bytes: Vec<u8> = (0..LEVEL_WINDOW_SAMPLES)
            .flat_map(|index| if index == 7 { loud } else { [0, 0] })
            .collect();
        recording.measure(&bytes);
        assert_eq!(recording.levels.len(), 1);
        assert!(recording.levels[0] > 0.99);
        assert_eq!(recording.samples, LEVEL_WINDOW_SAMPLES as u64);
    }
}
