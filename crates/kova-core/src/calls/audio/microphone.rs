use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use futures_util::FutureExt;
use livekit::webrtc::{audio_source::native::NativeAudioSource, prelude::AudioFrame};

use super::{CHUNK_FRAMES, SAMPLE_RATE, processor::Processor, settings, speaker::Delay};

pub(super) struct Microphone {
    pub source: NativeAudioSource,
    pub processor: Arc<Mutex<Processor>>,
    pub muted: Arc<AtomicBool>,
    pub delay: Arc<Delay>,
}

impl Microphone {
    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    pub fn send(&self, mut chunk: [i16; CHUNK_FRAMES], latency: Duration) {
        {
            let mut processor = self.processor.lock().expect("audio processor lock");
            processor.set_delay(self.delay.with_capture(latency));
            processor.clean(&mut chunk);
        }
        let gain = settings::input_gain();
        for sample in &mut chunk {
            *sample = (f32::from(*sample) * gain) as i16;
        }
        let _ = self
            .source
            .capture_frame(&AudioFrame {
                data: chunk.as_slice().into(),
                sample_rate: SAMPLE_RATE,
                num_channels: 1,
                samples_per_channel: CHUNK_FRAMES as u32,
            })
            .now_or_never();
    }
}
