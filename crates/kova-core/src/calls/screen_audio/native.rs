use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

pub(super) use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::{audio_source::AudioSourceOptions, prelude::AudioFrame};
use tokio::sync::oneshot;

use super::{ACTION, TRACK_NAME, capture};
use crate::{Error, calls::ShareAudio};

const START_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const SAMPLE_RATE: u32 = 48_000;
pub(super) const CHANNELS: u32 = 2;
pub(super) const FRAMES_PER_CHUNK: usize = 480;
pub(super) const SAMPLES_PER_CHUNK: usize = FRAMES_PER_CHUNK * CHANNELS as usize;
const SENT_QUIET_CHUNKS: usize = 50;

pub(crate) struct SoundCapture {
    pub source: NativeAudioSource,
    running: Arc<AtomicBool>,
}

impl SoundCapture {
    pub(crate) async fn start(target: ShareAudio) -> Result<Self, Error> {
        let capture = Self {
            source: NativeAudioSource::new(AudioSourceOptions::default(), SAMPLE_RATE, CHANNELS, 0),
            running: Arc::new(AtomicBool::new(true)),
        };
        let (ready, opened) = oneshot::channel();
        let (source, running) = (capture.source.clone(), capture.running.clone());
        thread::Builder::new()
            .name(TRACK_NAME.into())
            .spawn(move || capture::run(target, source, running, ready))
            .map_err(|error| Error::matrix(ACTION)(&error))?;
        match tokio::time::timeout(START_TIMEOUT, opened).await {
            Ok(Ok(result)) => result.map(|()| capture),
            Ok(Err(error)) => Err(Error::matrix(ACTION)(&error)),
            Err(_) => Err(Error::text(ACTION, "the sound server did not answer")),
        }
    }

    pub(super) fn end(&self) {
        self.running.store(false, Ordering::Release);
    }
}

impl Drop for SoundCapture {
    fn drop(&mut self) {
        self.end();
    }
}

pub(super) struct Chunker {
    source: NativeAudioSource,
    pending: Vec<i16>,
    quiet_chunks: usize,
}

impl Chunker {
    pub(super) fn new(source: NativeAudioSource) -> Self {
        Self {
            source,
            pending: Vec::new(),
            quiet_chunks: 0,
        }
    }

    #[cfg(any(not(target_os = "macos"), test))]
    pub(super) fn push(&mut self, bytes: &[u8]) {
        self.push_samples(
            bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|sample| i16::from_le_bytes(*sample)),
        );
    }

    pub(super) fn push_samples(&mut self, samples: impl Iterator<Item = i16>) {
        self.pending.extend(samples);
        let whole = self.pending.len() / SAMPLES_PER_CHUNK * SAMPLES_PER_CHUNK;
        for chunk in self.pending[..whole].as_chunks::<SAMPLES_PER_CHUNK>().0 {
            self.quiet_chunks = quiet_chunks(self.quiet_chunks, chunk);
            if self.quiet_chunks > SENT_QUIET_CHUNKS {
                continue;
            }
            let frame = AudioFrame {
                data: chunk.as_slice().into(),
                sample_rate: SAMPLE_RATE,
                num_channels: CHANNELS,
                samples_per_channel: FRAMES_PER_CHUNK as u32,
            };
            let _ = futures_util::FutureExt::now_or_never(self.source.capture_frame(&frame));
        }
        self.pending.drain(..whole);
    }
}

fn quiet_chunks(before: usize, chunk: &[i16]) -> usize {
    if chunk.iter().all(|sample| *sample == 0) {
        before.saturating_add(1)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_ends_a_quiet_stretch() {
        assert_eq!(quiet_chunks(50, &[0, 0]), 51);
        assert_eq!(quiet_chunks(51, &[0, -1]), 0);
    }

    #[test]
    fn chunker_keeps_the_partial_tail() {
        let mut chunker = Chunker::new(NativeAudioSource::new(
            AudioSourceOptions::default(),
            SAMPLE_RATE,
            CHANNELS,
            0,
        ));
        chunker.push(&vec![0u8; (SAMPLES_PER_CHUNK + 3) * 2]);
        assert_eq!(chunker.pending.len(), 3);
    }
}
