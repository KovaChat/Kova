use livekit::sound::{self, Clip};

use super::{
    CHANNELS, SAMPLE_RATE, settings,
    sounds::{VOLUME, samples},
    web::floats,
};
use crate::calls::devices::{self, Direction};

// A sound that ends when this is dropped.
pub(super) struct Playing {
    _sound: sound::Playing,
}

impl Playing {
    pub fn once(bytes: &[u8]) -> Self {
        Self::start(bytes, false)
    }

    pub fn again_and_again(bytes: &[u8]) -> Self {
        Self::start(bytes, true)
    }

    fn start(bytes: &[u8], repeats: bool) -> Self {
        let clip = Clip {
            samples: &floats(&samples(bytes)),
            rate: SAMPLE_RATE,
            channels: CHANNELS as u32,
        };
        let speaker = devices::chosen(Direction::Output);
        let gain = VOLUME * settings::output_gain();
        Self {
            _sound: sound::Playing::start(speaker.as_deref(), &clip, gain, repeats),
        }
    }
}
