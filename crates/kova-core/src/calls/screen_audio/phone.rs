use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
    },
    time::Duration,
};

use tokio::sync::oneshot;

use super::{Chunker, NativeAudioSource, ShareAudio};
use crate::Error;

const STILL_WANTED_INTERVAL: Duration = Duration::from_millis(500);

static SOUNDS: Mutex<Option<Sender<Vec<u8>>>> = Mutex::new(None);

pub fn screen_sound(samples: Vec<u8>) {
    if let Some(sounds) = SOUNDS.lock().expect("screen sound lock").as_ref() {
        let _ = sounds.send(samples);
    }
}

pub(super) fn run(
    _: ShareAudio,
    source: NativeAudioSource,
    running: Arc<AtomicBool>,
    ready: oneshot::Sender<Result<(), Error>>,
) {
    let (sounds, arrived) = mpsc::channel();
    *SOUNDS.lock().expect("screen sound lock") = Some(sounds);
    let _ = ready.send(Ok(()));
    let mut chunker = Chunker::new(source);
    while running.load(Ordering::Acquire) {
        if let Ok(samples) = arrived.recv_timeout(STILL_WANTED_INTERVAL) {
            chunker.push(&samples);
        }
    }
}
