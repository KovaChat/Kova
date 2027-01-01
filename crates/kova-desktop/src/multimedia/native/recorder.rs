use std::sync::{Arc, Mutex, MutexGuard};

use gpui::{App, Task};
use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSink, AppSinkCallbacks};

use crate::multimedia::levels::{Recording, VoiceClip};

const INPUT: &str = "input";
const PIPELINE: &str = "audioconvert name=input ! audioresample \
    ! audio/x-raw,format=S16LE,channels=1,rate=48000 ! tee name=split \
    split. ! queue ! opusenc bitrate=32000 ! oggmux ! appsink name=encoded sync=false \
    split. ! queue ! appsink name=levels sync=false";
const STOP_TIMEOUT_SECONDS: u64 = 5;
const DEFAULT_SOURCE: &str = "autoaudiosrc";

#[cfg(target_os = "windows")]
const CHOSEN_SOURCE: (&str, &str) = ("wasapi2src", "device");
#[cfg(target_os = "macos")]
const CHOSEN_SOURCE: (&str, &str) = ("osxaudiosrc", "unique-id");
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const CHOSEN_SOURCE: (&str, &str) = ("pulsesrc", "device");

pub struct Recorder {
    pipeline: gst::Element,
    recording: Arc<Mutex<Recorded>>,
}

#[derive(Default)]
struct Recorded {
    levels: Recording,
    ogg: Vec<u8>,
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
        let recording = Arc::new(Mutex::new(Recorded::default()));
        let sink = |name: &str| bin.by_name(name)?.downcast::<AppSink>().ok();
        let (encoded, levels) = (sink("encoded")?, sink("levels")?);
        let encoded_recording = recording.clone();
        encoded.set_callbacks(
            AppSinkCallbacks::builder()
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
                    let map = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
                    lock(&encoded_recording).ogg.extend_from_slice(&map);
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
                    lock(&levels_recording).levels.measure(&map);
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
        lock(&self.recording).levels.duration_ms()
    }

    pub fn pause(&self) {
        let _ = self.pipeline.set_state(gst::State::Paused);
    }

    /// Says whether the microphone stopped working.
    pub fn failed(&self) -> bool {
        self.pipeline
            .bus()
            .and_then(|bus| bus.pop_filtered(&[gst::MessageType::Error]))
            .is_some()
    }

    pub fn finish(self, cx: &App) -> Task<Option<VoiceClip>> {
        cx.background_executor().spawn(async move { self.stop() })
    }

    fn stop(self) -> Option<VoiceClip> {
        self.pipeline.set_state(gst::State::Playing).ok()?;
        self.pipeline.send_event(gst::event::Eos::new());
        if let Some(bus) = self.pipeline.bus() {
            let _ = bus.timed_pop_filtered(
                gst::ClockTime::from_seconds(STOP_TIMEOUT_SECONDS),
                &[gst::MessageType::Eos, gst::MessageType::Error],
            );
        }
        let _ = self.pipeline.set_state(gst::State::Null);
        let recorded = std::mem::take(&mut *lock(&self.recording));
        recorded.levels.clip(recorded.ogg)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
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

fn lock(recording: &Mutex<Recorded>) -> MutexGuard<'_, Recorded> {
    recording
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
