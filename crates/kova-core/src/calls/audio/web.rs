use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use livekit::{
    sound::{Clip, Mix},
    webrtc::{audio_source::native::NativeAudioSource, audio_track::RtcAudioTrack},
};
use tokio::sync::mpsc::UnboundedSender;

use super::{CHANNELS, SAMPLE_RATE, settings};
use crate::{
    Error,
    calls::devices::{self, Direction},
};

pub(super) fn floats(samples: &[i16]) -> Vec<f32> {
    samples
        .iter()
        .map(|sample| f32::from(*sample) / f32::from(i16::MAX))
        .collect()
}

#[derive(Clone, PartialEq, Eq)]
struct Opened {
    device: Option<Arc<str>>,
    suppression: bool,
}

impl Opened {
    fn wanted(direction: Direction) -> Self {
        Self {
            device: devices::chosen(direction),
            suppression: direction == Direction::Input && settings::noise_suppression(),
        }
    }
}

pub(crate) struct CallAudio {
    mix: Mix,
    source: NativeAudioSource,
    muted: AtomicBool,
    deafened: AtomicBool,
    input: Option<Opened>,
    output: Option<Opened>,
}

impl CallAudio {
    pub fn new(lost: UnboundedSender<Direction>) -> Self {
        Self {
            mix: Mix::new(move || {
                let _ = lost.send(Direction::Input);
            }),
            source: NativeAudioSource::new(),
            muted: AtomicBool::default(),
            deafened: AtomicBool::default(),
            input: None,
            output: None,
        }
    }

    pub fn source(&self) -> NativeAudioSource {
        self.source.clone()
    }

    pub fn has_input(&self) -> bool {
        self.input.is_some()
    }

    pub fn set_muted(&self, muted: bool) -> bool {
        let changed = self.muted.swap(muted, Ordering::Relaxed) != muted;
        self.apply_levels();
        changed
    }

    pub fn set_deafened(&self, deafened: bool) {
        self.deafened.store(deafened, Ordering::Relaxed);
        self.apply_levels();
    }

    fn apply_levels(&self) {
        let unless = |off: &AtomicBool, gain| match off.load(Ordering::Relaxed) {
            true => 0.0,
            false => gain,
        };
        self.mix.set_levels(
            unless(&self.muted, settings::input_gain()),
            unless(&self.deafened, settings::output_gain()),
        );
    }

    pub async fn open(&mut self, direction: Direction) -> Result<(), Error> {
        let wanted = Opened::wanted(direction);
        let device = wanted.device.as_deref();
        let (action, opened) = match direction {
            Direction::Input => {
                self.input = None;
                let suppression = wanted.suppression;
                let opened = self.mix.open_microphone(&self.source, device, suppression);
                ("open the microphone", opened.await)
            }
            Direction::Output => {
                self.output = None;
                ("open the speaker", self.mix.open_speaker(device).await)
            }
        };
        opened.map_err(|error| Error::text(action, error))?;
        match direction {
            Direction::Input => self.input = Some(wanted),
            Direction::Output => self.output = Some(wanted),
        }
        self.apply_levels();
        Ok(())
    }

    pub async fn follow_choice(&mut self) -> Result<(), Error> {
        self.apply_levels();
        for direction in [Direction::Input, Direction::Output] {
            let opened = match direction {
                Direction::Input => &self.input,
                Direction::Output => &self.output,
            };
            if opened.as_ref() != Some(&Opened::wanted(direction)) {
                self.open(direction).await?;
            }
        }
        Ok(())
    }

    pub fn set_gain(&self, id: &str, gain: f32) {
        self.mix.set_gain(id, gain);
    }

    pub fn play(&mut self, id: Arc<str>, track: RtcAudioTrack, gain: f32) {
        self.mix.play(&id, &track, gain);
    }

    pub fn stop_playing(&mut self, id: &str) {
        self.mix.stop(id);
    }

    pub fn play_clip(&self, id: &str, samples: Vec<i16>, gain: f32) {
        let clip = Clip {
            samples: &floats(&samples),
            rate: SAMPLE_RATE,
            channels: CHANNELS as u32,
        };
        self.mix.play_clip(id, &clip, gain);
    }

    pub fn stop_clips(&self, id: &str) {
        self.mix.stop_clips(id);
    }

    pub fn set_clip_gain(&self, id: &str, gain: f32) {
        self.mix.set_clip_gain(id, gain);
    }
}
