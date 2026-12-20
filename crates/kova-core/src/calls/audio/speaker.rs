use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use super::{CHANNELS, CHUNK_FRAMES, CHUNK_SAMPLES, mixer::Mixer, processor::Processor, settings};

const MAX_DELAY_MS: u128 = 500;

#[derive(Default)]
pub(super) struct Delay {
    playback_ms: AtomicU32,
}

impl Delay {
    pub fn set_playback(&self, latency: Duration) {
        let milliseconds = latency.as_millis().min(MAX_DELAY_MS) as u32;
        self.playback_ms.store(milliseconds, Ordering::Relaxed);
    }

    pub fn with_capture(&self, latency: Duration) -> i32 {
        let capture = latency.as_millis().min(MAX_DELAY_MS) as i32;
        capture + self.playback_ms.load(Ordering::Relaxed) as i32
    }
}

pub(super) struct Speaker {
    pub mixer: Arc<Mixer<Arc<str>>>,
    pub processor: Arc<Mutex<Processor>>,
    pub delay: Arc<Delay>,
}

impl Speaker {
    pub fn next_chunk(&self) -> [i16; CHUNK_SAMPLES] {
        let mut mixed = [0.0; CHUNK_SAMPLES];
        let heard = self.mixer.mix(&mut mixed);
        let gain = settings::output_gain();
        let chunk = mixed.map(|sample| (sample * gain) as i16);
        if heard {
            let mut mono = [0i16; CHUNK_FRAMES];
            for (mono, frame) in mono.iter_mut().zip(chunk.as_chunks::<CHANNELS>().0) {
                *mono = frame[0].midpoint(frame[1]);
            }
            self.processor
                .lock()
                .expect("audio processor lock")
                .played(&mut mono);
        }
        chunk
    }
}
