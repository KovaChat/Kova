use std::{collections::VecDeque, sync::Arc, time::Duration};

use cpal::{
    Device, ErrorKind, InputCallbackInfo, OutputCallbackInfo, Stream, StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};
use livekit::webrtc::native::audio_resampler::AudioResampler;
use tokio::sync::mpsc::UnboundedSender;

use super::{
    CHANNELS, CHUNK_FRAMES, CHUNKS_PER_SECOND, SAMPLE_RATE, microphone::Microphone,
    speaker::Speaker,
};
use crate::calls::devices::{self, Direction};

pub(super) struct Open {
    device: Option<Arc<str>>,
    _stream: Stream,
}

impl Open {
    pub async fn input(
        microphone: Microphone,
        lost: UnboundedSender<Direction>,
    ) -> Result<Self, cpal::Error> {
        let direction = Direction::Input;
        Self::new(direction, move |device| {
            let config: StreamConfig = device.default_input_config()?.into();
            let mut input = Input {
                microphone,
                resampler: AudioResampler::default(),
                channels: config.channels.into(),
                sample_rate: config.sample_rate,
                pending: Vec::new(),
            };
            device.build_input_stream(
                devices::low_latency(config),
                move |samples: &[f32], info| input.capture(samples, info),
                failed(direction, lost),
                None,
            )
        })
        .await
    }

    pub async fn output(
        speaker: Speaker,
        lost: UnboundedSender<Direction>,
    ) -> Result<Self, cpal::Error> {
        let direction = Direction::Output;
        Self::new(direction, move |device| {
            let config: StreamConfig = device.default_output_config()?.into();
            let mut output = Output {
                speaker,
                resampler: AudioResampler::default(),
                channels: config.channels.into(),
                sample_rate: config.sample_rate,
                pending: VecDeque::new(),
            };
            device.build_output_stream(
                devices::low_latency(config),
                move |samples: &mut [f32], info| output.fill(samples, info),
                failed(direction, lost),
                None,
            )
        })
        .await
    }

    async fn new(
        direction: Direction,
        build: impl FnOnce(&Device) -> Result<Stream, cpal::Error> + Send + 'static,
    ) -> Result<Self, cpal::Error> {
        let device = devices::chosen(direction);
        let id = device.clone();
        let stream = tokio::task::spawn_blocking(move || {
            let device = devices::find(direction, id.as_deref())
                .ok_or_else(|| cpal::Error::from(ErrorKind::DeviceNotAvailable))?;
            let stream = build(&device)?;
            stream.play()?;
            Ok::<_, cpal::Error>(stream)
        })
        .await
        .map_err(|error| cpal::Error::with_message(ErrorKind::Other, error.to_string()))??;
        Ok(Self {
            device,
            _stream: stream,
        })
    }

    pub fn follows_choice(&self, direction: Direction) -> bool {
        self.device == devices::chosen(direction)
    }
}

fn failed(direction: Direction, lost: UnboundedSender<Direction>) -> impl FnMut(cpal::Error) {
    move |error| {
        if matches!(
            error.kind(),
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated
        ) {
            let _ = lost.send(direction);
        }
    }
}

struct Input {
    microphone: Microphone,
    resampler: AudioResampler,
    channels: usize,
    sample_rate: u32,
    pending: Vec<i16>,
}

impl Input {
    fn capture(&mut self, samples: &[f32], info: &InputCallbackInfo) {
        if self.microphone.is_muted() {
            self.pending.clear();
            return;
        }
        let timestamp = info.timestamp();
        let latency = timestamp.callback.duration_since(timestamp.capture);
        let chunk_frames = (self.sample_rate / CHUNKS_PER_SECOND) as usize;
        for frame in samples.chunks_exact(self.channels) {
            let mono = frame.iter().sum::<f32>() / self.channels as f32;
            self.pending.push((mono * f32::from(i16::MAX)) as i16);
            if self.pending.len() == chunk_frames {
                self.send(latency);
                self.pending.clear();
            }
        }
    }

    fn send(&mut self, latency: Duration) {
        let mut chunk = [0i16; CHUNK_FRAMES];
        if self.sample_rate == SAMPLE_RATE {
            chunk.copy_from_slice(&self.pending);
        } else {
            let resampled = self.resampler.remix_and_resample(
                &self.pending,
                self.pending.len() as u32,
                1,
                self.sample_rate,
                1,
                SAMPLE_RATE,
            );
            let length = resampled.len().min(CHUNK_FRAMES);
            chunk[..length].copy_from_slice(&resampled[..length]);
        }
        self.microphone.send(chunk, latency);
    }
}

struct Output {
    speaker: Speaker,
    resampler: AudioResampler,
    channels: usize,
    sample_rate: u32,
    pending: VecDeque<i16>,
}

impl Output {
    fn fill(&mut self, samples: &mut [f32], info: &OutputCallbackInfo) {
        let timestamp = info.timestamp();
        let latency = timestamp.playback.duration_since(timestamp.callback);
        self.speaker.delay.set_playback(latency);
        let needed = samples.len() / self.channels * CHANNELS;
        while self.pending.len() < needed {
            self.next_chunk();
        }
        for frame in samples.chunks_exact_mut(self.channels) {
            let left = self.next_sample();
            let right = self.next_sample();
            match frame {
                [mono] => *mono = (left + right) / CHANNELS as f32,
                [first, second, rest @ ..] => {
                    (*first, *second) = (left, right);
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
    }

    fn next_sample(&mut self) -> f32 {
        f32::from(self.pending.pop_front().unwrap_or_default()) / f32::from(i16::MAX)
    }

    fn next_chunk(&mut self) {
        let chunk = self.speaker.next_chunk();
        if self.sample_rate == SAMPLE_RATE {
            self.pending.extend(chunk);
        } else {
            let resampled = self.resampler.remix_and_resample(
                &chunk,
                CHUNK_FRAMES as u32,
                CHANNELS as u32,
                SAMPLE_RATE,
                CHANNELS as u32,
                self.sample_rate,
            );
            self.pending.extend(resampled);
        }
    }
}
