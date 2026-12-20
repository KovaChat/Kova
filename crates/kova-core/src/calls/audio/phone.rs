use std::{
    convert::Infallible,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

use tokio::sync::mpsc::UnboundedSender;

use super::{CHUNK_FRAMES, CHUNK_SAMPLES, microphone::Microphone, speaker::Speaker};
use crate::calls::devices::Direction;

static MICROPHONE: Mutex<Weak<Microphone>> = Mutex::new(Weak::new());
static SPEAKER: Mutex<Weak<Speaker>> = Mutex::new(Weak::new());

pub(super) enum Open {
    Input { _microphone: Arc<Microphone> },
    Output { _speaker: Arc<Speaker> },
}

impl Open {
    pub async fn input(
        microphone: Microphone,
        _: UnboundedSender<Direction>,
    ) -> Result<Self, Infallible> {
        let microphone = Arc::new(microphone);
        *MICROPHONE.lock().expect("microphone lock") = Arc::downgrade(&microphone);
        Ok(Self::Input {
            _microphone: microphone,
        })
    }

    pub async fn output(
        speaker: Speaker,
        _: UnboundedSender<Direction>,
    ) -> Result<Self, Infallible> {
        let speaker = Arc::new(speaker);
        *SPEAKER.lock().expect("speaker lock") = Arc::downgrade(&speaker);
        Ok(Self::Output { _speaker: speaker })
    }

    pub fn follows_choice(&self, _: Direction) -> bool {
        true
    }
}

pub struct Ringtone;

impl Ringtone {
    pub fn start() -> Self {
        Self
    }
}

pub fn recorded(samples: &[i16; CHUNK_FRAMES], latency: Duration) {
    let microphone = MICROPHONE.lock().expect("microphone lock").upgrade();
    if let Some(microphone) = microphone.filter(|microphone| !microphone.is_muted()) {
        microphone.send(*samples, latency);
    }
}

pub fn next_sound(latency: Duration) -> [i16; CHUNK_SAMPLES] {
    let speaker = SPEAKER.lock().expect("speaker lock").upgrade();
    speaker.map_or([0; CHUNK_SAMPLES], |speaker| {
        speaker.delay.set_playback(latency);
        speaker.next_chunk()
    })
}
