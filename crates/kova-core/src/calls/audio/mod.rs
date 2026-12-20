#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop;
mod microphone;
pub(super) mod mixer;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) mod phone;
mod processor;
pub(super) mod settings;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod sounds;
mod speaker;

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use futures_util::StreamExt;
use livekit::webrtc::{
    audio_source::{AudioSourceOptions, native::NativeAudioSource},
    audio_stream::native::NativeAudioStream,
    audio_track::RtcAudioTrack,
};
use tokio::{sync::mpsc::UnboundedSender, task::JoinHandle};

use super::devices::Direction;
use crate::Error;
use microphone::Microphone;
use mixer::Mixer;
use processor::Processor;
use speaker::{Delay, Speaker};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use desktop::Open;
#[cfg(any(target_os = "android", target_os = "ios"))]
use phone::Open;

#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) use phone::Ringtone;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(super) use sounds::Ringtone;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use sounds::{Chime, set_rings};

pub(crate) const SAMPLE_RATE: u32 = 48_000;
pub(super) const CHUNKS_PER_SECOND: u32 = 100;
pub(crate) const CHANNELS: usize = 2;
pub const CHUNK_FRAMES: usize = (SAMPLE_RATE / CHUNKS_PER_SECOND) as usize;
pub(super) const CHUNK_SAMPLES: usize = CHUNK_FRAMES * CHANNELS;

pub(crate) struct CallAudio {
    source: NativeAudioSource,
    mixer: Arc<Mixer<Arc<str>>>,
    processor: Arc<Mutex<Processor>>,
    delay: Arc<Delay>,
    muted: Arc<AtomicBool>,
    input: Option<Open>,
    output: Option<Open>,
    voices: Vec<(Arc<str>, JoinHandle<()>)>,
    lost: UnboundedSender<Direction>,
}

impl CallAudio {
    pub fn new(lost: UnboundedSender<Direction>) -> Self {
        Self {
            source: NativeAudioSource::new(AudioSourceOptions::default(), SAMPLE_RATE, 1, 0),
            mixer: Arc::default(),
            processor: Arc::new(Mutex::new(Processor::new())),
            delay: Arc::default(),
            muted: Arc::default(),
            input: None,
            output: None,
            voices: Vec::new(),
            lost,
        }
    }

    pub fn source(&self) -> NativeAudioSource {
        self.source.clone()
    }

    pub fn has_input(&self) -> bool {
        self.input.is_some()
    }

    pub fn set_muted(&self, muted: bool) -> bool {
        self.muted.swap(muted, Ordering::Relaxed) != muted
    }

    pub fn set_deafened(&self, deafened: bool) {
        self.mixer.set_silent(deafened);
    }

    pub async fn open(&mut self, direction: Direction) -> Result<(), Error> {
        let action = match direction {
            Direction::Input => {
                self.input = None;
                "open the microphone"
            }
            Direction::Output => {
                self.output = None;
                "open the speaker"
            }
        };
        let open = match direction {
            Direction::Input => Open::input(self.microphone(), self.lost.clone()).await,
            Direction::Output => Open::output(self.speaker(), self.lost.clone()).await,
        };
        let open = Some(open.map_err(|error| Error::matrix(action)(&error))?);
        match direction {
            Direction::Input => self.input = open,
            Direction::Output => self.output = open,
        }
        Ok(())
    }

    pub async fn follow_choice(&mut self) -> Result<(), Error> {
        for direction in [Direction::Input, Direction::Output] {
            let open = match direction {
                Direction::Input => &self.input,
                Direction::Output => &self.output,
            };
            if open
                .as_ref()
                .is_none_or(|open| !open.follows_choice(direction))
            {
                self.open(direction).await?;
            }
        }
        Ok(())
    }

    pub fn set_gain(&self, id: &str, gain: f32) {
        self.mixer.set_gain(&id.into(), gain);
    }

    pub fn play(&mut self, id: Arc<str>, track: RtcAudioTrack, gain: f32) {
        let mut stream = NativeAudioStream::new(track, SAMPLE_RATE as i32, CHANNELS as i32);
        self.mixer.add(id.clone());
        self.mixer.set_gain(&id, gain);
        let (mixer, voice) = (self.mixer.clone(), id.clone());
        let task = tokio::spawn(async move {
            while let Some(frame) = stream.next().await {
                mixer.push(&voice, &frame.data);
            }
        });
        self.voices.push((id, task));
    }

    pub fn play_clip(&self, id: &str, samples: Vec<i16>, gain: f32) {
        self.mixer.add_clip(id.into(), samples, gain);
    }

    pub fn stop_clips(&self, id: &str) {
        self.mixer.remove_clips(&id.into());
    }

    pub fn set_clip_gain(&self, id: &str, gain: f32) {
        self.mixer.set_clip_gain(&id.into(), gain);
    }

    pub fn stop_playing(&mut self, id: &str) {
        self.voices.retain(|(voice, task)| {
            let stopped = &**voice == id;
            if stopped {
                task.abort();
                self.mixer.remove(voice);
            }
            !stopped
        });
    }

    fn microphone(&self) -> Microphone {
        Microphone {
            source: self.source.clone(),
            processor: self.processor.clone(),
            muted: self.muted.clone(),
            delay: self.delay.clone(),
        }
    }

    fn speaker(&self) -> Speaker {
        Speaker {
            mixer: self.mixer.clone(),
            processor: self.processor.clone(),
            delay: self.delay.clone(),
        }
    }
}

impl Drop for CallAudio {
    fn drop(&mut self) {
        for (_, task) in &self.voices {
            task.abort();
        }
    }
}
