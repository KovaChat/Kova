use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use kova_platform::clock::Instant;

use super::playing::Playing;
use crate::soundboard::decode::decode;

const RINGTONE: &[u8] = include_bytes!("../../../../../assets/sounds/raw/ringtone.ogg");
const MESSAGE: &[u8] = include_bytes!("../../../../../assets/sounds/raw/message.ogg");
const INVITE: &[u8] = include_bytes!("../../../../../assets/sounds/raw/invite.ogg");
const MUTE: &[u8] = include_bytes!("../../../../../assets/sounds/raw/mute.ogg");
const UNMUTE: &[u8] = include_bytes!("../../../../../assets/sounds/raw/unmute.ogg");
const DEAFEN: &[u8] = include_bytes!("../../../../../assets/sounds/raw/deafen.ogg");
const UNDEAFEN: &[u8] = include_bytes!("../../../../../assets/sounds/raw/undeafen.ogg");
const LONGEST_SECONDS: usize = 20;
pub(super) const VOLUME: f32 = 0.5;
const QUIET_AFTER_A_SOUND: Duration = Duration::from_secs(3);

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

static RINGS: AtomicBool = AtomicBool::new(true);
static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    Message,
    Invite,
    Call,
    Mute,
    Unmute,
    Deafen,
    Undeafen,
}

impl Chime {
    pub fn play(self) {
        if matches!(self, Self::Message | Self::Invite) {
            let now = Instant::now();
            let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
            if !is_due(*last, now) {
                return;
            }
            *last = Some(now);
        }
        self.preview();
    }

    pub fn preview(self) {
        *PLAYING.lock().unwrap_or_else(PoisonError::into_inner) = Some(Playing::once(self.bytes()));
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Message => MESSAGE,
            Self::Invite => INVITE,
            Self::Call => RINGTONE,
            Self::Mute => MUTE,
            Self::Unmute => UNMUTE,
            Self::Deafen => DEAFEN,
            Self::Undeafen => UNDEAFEN,
        }
    }
}

pub fn set_rings(rings: bool) {
    RINGS.store(rings, Ordering::Relaxed);
}

fn is_due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= QUIET_AFTER_A_SOUND)
}

pub struct Ringtone {
    _playing: Option<Playing>,
}

impl Ringtone {
    pub fn start() -> Self {
        let rings = RINGS.load(Ordering::Relaxed);
        Self {
            _playing: rings.then(|| Playing::again_and_again(RINGTONE)),
        }
    }
}

pub(super) fn samples(sound: &[u8]) -> Vec<i16> {
    decode(sound.to_vec(), LONGEST_SECONDS).expect("the bundled sounds are playable")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calls::audio::{CHANNELS, SAMPLE_RATE};

    const SILENCE: i16 = 300;

    #[test]
    fn the_ringtone_is_heard_and_fades_out_before_it_repeats() {
        let sound = samples(RINGTONE);
        let seconds = sound.len() / CHANNELS / SAMPLE_RATE as usize;
        assert!((10..LONGEST_SECONDS).contains(&seconds));
        assert!(sound.iter().any(|sample| sample.unsigned_abs() > 10_000));
        let end = sound.last_chunk::<CHANNELS>().unwrap();
        assert!(end.iter().all(|sample| sample.abs() < SILENCE));
    }

    #[test]
    fn sounds_for_messages_are_short_and_not_played_back_to_back() {
        for sound in [MESSAGE, INVITE] {
            let length = samples(sound).len() / CHANNELS;
            assert!((SAMPLE_RATE as usize..2 * SAMPLE_RATE as usize).contains(&length));
        }
        for sound in [MUTE, UNMUTE, DEAFEN, UNDEAFEN] {
            let length = samples(sound).len() / CHANNELS;
            assert!((1..SAMPLE_RATE as usize).contains(&length));
        }
        let now = Instant::now();
        assert!(is_due(None, now));
        assert!(!is_due(Some(now), now + QUIET_AFTER_A_SOUND / 2));
        assert!(is_due(Some(now), now + QUIET_AFTER_A_SOUND));
    }
}
