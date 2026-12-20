use std::sync::{Arc, Mutex, MutexGuard};

use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use super::audio::settings::{DEFAULT_VOLUME, MAX_VOLUME, PERCENT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonVolume {
    pub muted: bool,
    pub voice: u32,
    pub stream: u32,
    pub soundboard: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sound {
    Voice,
    Stream,
    Soundboard,
}

type Volumes = FxHashMap<Arc<str>, PersonVolume>;

static VOLUMES: Mutex<Option<Volumes>> = Mutex::new(None);

impl Default for PersonVolume {
    fn default() -> Self {
        Self {
            muted: false,
            voice: DEFAULT_VOLUME,
            stream: DEFAULT_VOLUME,
            soundboard: DEFAULT_VOLUME,
        }
    }
}

impl PersonVolume {
    fn gain(self, sound: Sound) -> f32 {
        let volume = match sound {
            _ if self.muted => 0,
            Sound::Voice => self.voice,
            Sound::Stream => self.stream,
            Sound::Soundboard => self.soundboard,
        };
        volume.min(MAX_VOLUME) as f32 / PERCENT
    }
}

fn volumes() -> MutexGuard<'static, Option<Volumes>> {
    VOLUMES.lock().expect("volume lock")
}

pub(crate) fn store(people: Vec<(Arc<str>, PersonVolume)>) {
    *volumes() = Some(people.into_iter().collect());
}

pub(super) fn gain(user_id: &str, sound: Sound) -> f32 {
    volumes()
        .as_ref()
        .and_then(|people| people.get(user_id).copied())
        .unwrap_or_default()
        .gain(sound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_muted_person_is_silent_everywhere() {
        let person = PersonVolume {
            voice: 50,
            stream: 900,
            ..PersonVolume::default()
        };
        assert_eq!(person.gain(Sound::Voice), 0.5);
        assert_eq!(person.gain(Sound::Stream), 2.0);
        let person = PersonVolume {
            muted: true,
            ..person
        };
        assert_eq!(person.gain(Sound::Voice), 0.0);
        assert_eq!(person.gain(Sound::Stream), 0.0);
    }
}
