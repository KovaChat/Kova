use livekit::webrtc::native::apm::AudioProcessingModule;

use super::{CHUNK_FRAMES, SAMPLE_RATE, settings};

pub(super) struct Processor {
    module: AudioProcessingModule,
    noise_suppression: bool,
}

impl Processor {
    pub fn new() -> Self {
        let noise_suppression = settings::noise_suppression();
        Self {
            module: AudioProcessingModule::new(true, true, true, noise_suppression),
            noise_suppression,
        }
    }

    pub fn clean(&mut self, chunk: &mut [i16; CHUNK_FRAMES]) {
        if self.noise_suppression != settings::noise_suppression() {
            *self = Self::new();
        }
        let _ = self.module.process_stream(chunk, SAMPLE_RATE as i32, 1);
    }

    pub fn played(&mut self, chunk: &mut [i16; CHUNK_FRAMES]) {
        let _ = self
            .module
            .process_reverse_stream(chunk, SAMPLE_RATE as i32, 1);
    }

    pub fn set_delay(&mut self, milliseconds: i32) {
        let _ = self.module.set_stream_delay_ms(milliseconds);
    }
}
