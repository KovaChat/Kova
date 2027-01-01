use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use crate::{
    Error, UploadSource,
    calls::{CHANNELS, SAMPLE_RATE},
    media::mime_type,
    one_line::one_line,
};

use super::{
    MAX_BYTES, MAX_SOUND_SECONDS, cut,
    decode::{Unplayable, decode},
};

const ACTION: &str = "open the sound";
const SAVE_ACTION: &str = "save the sound";
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SOURCE_SECONDS: usize = 5 * 60;
const FEWEST_PEAKS: usize = 240;
const PEAKS_PER_SECOND: u64 = 20;
const CUT_TYPE: &str = "audio/ogg";
const TOO_LARGE: &str = "Pick a file of at most 64 MB.";
const TOO_LONG: &str = "Pick a file of at most 5 minutes.";
const UNKNOWN: &str = "Kova can't play this file. Try an MP3, OGG, WAV, FLAC or M4A file.";
const CUT_IT: &str = "Cut it to at most 15 seconds first.";
const EMPTY: &str = "Pick a longer part.";

#[derive(Clone, Debug, PartialEq)]
pub struct SoundDraft {
    pub name: Arc<str>,
    pub duration_ms: u64,
    pub peaks: Vec<f32>,
}

pub(super) struct Opened {
    bytes: Vec<u8>,
    kind: mime::Mime,
    samples: Vec<i16>,
    duration_ms: u64,
}

pub(super) struct Upload {
    pub bytes: Vec<u8>,
    pub kind: mime::Mime,
    pub duration_ms: u64,
}

#[derive(Clone, Default)]
pub(super) struct Drafts(Arc<Mutex<Option<Arc<Opened>>>>);

impl Drafts {
    pub fn get(&self) -> Option<Arc<Opened>> {
        self.0.lock().expect("sound draft lock").clone()
    }

    pub fn set(&self, opened: Option<Arc<Opened>>) {
        *self.0.lock().expect("sound draft lock") = opened;
    }
}

fn refused(action: &'static str, reason: &'static str) -> Error {
    Error::Refused { action, reason }
}

pub(super) async fn open(source: UploadSource) -> Result<(SoundDraft, Opened), Error> {
    let (bytes, file) = read(source).await?;
    let path = Path::new(&file);
    let kind = mime_type(path);
    let name = one_line(&path.file_stem().unwrap_or_default().to_string_lossy()).into();
    kova_platform::task::spawn_blocking(move || {
        let samples = decode(bytes.clone(), MAX_SOURCE_SECONDS)?;
        let frames = (samples.len() / CHANNELS) as u64;
        let duration_ms = (frames * 1000).div_ceil(u64::from(SAMPLE_RATE));
        let draft = SoundDraft {
            name,
            duration_ms,
            peaks: cut::peaks(&samples, peak_count(duration_ms)),
        };
        let opened = Opened {
            bytes,
            kind,
            samples,
            duration_ms,
        };
        Ok((draft, opened))
    })
    .await
    .unwrap_or(Err(Unplayable::Unknown))
    .map_err(|problem| {
        refused(
            ACTION,
            match problem {
                Unplayable::TooLong => TOO_LONG,
                Unplayable::Unknown => UNKNOWN,
            },
        )
    })
}

fn peak_count(duration_ms: u64) -> usize {
    usize::try_from(duration_ms * PEAKS_PER_SECOND / 1000)
        .unwrap_or(FEWEST_PEAKS)
        .max(FEWEST_PEAKS)
}

async fn read(source: UploadSource) -> Result<(Vec<u8>, String), Error> {
    match source {
        UploadSource::Data { bytes, .. } if bytes.len() as u64 > MAX_SOURCE_BYTES => {
            Err(refused(ACTION, TOO_LARGE))
        }
        UploadSource::Data { bytes, name } => Ok((bytes, name)),
        UploadSource::Path(path) => {
            let file = kova_platform::async_fs::metadata(&path)
                .await
                .map_err(Error::Storage)?;
            if file.len() > MAX_SOURCE_BYTES {
                return Err(refused(ACTION, TOO_LARGE));
            }
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let bytes = kova_platform::async_fs::read(&path)
                .await
                .map_err(Error::Storage)?;
            Ok((bytes, name))
        }
    }
}

impl Opened {
    pub fn part(&self, start_ms: u64, end_ms: u64) -> Vec<i16> {
        let part = cut::range(&self.samples, start_ms, end_ms);
        if self.is_whole(start_ms, end_ms) {
            part.to_vec()
        } else {
            cut::faded(part)
        }
    }

    pub fn upload(&self, start_ms: u64, end_ms: u64) -> Result<Upload, Error> {
        let longest = (MAX_SOUND_SECONDS * 1000) as u64;
        let duration_ms = end_ms.min(self.duration_ms).saturating_sub(start_ms);
        if duration_ms > longest {
            return Err(refused(SAVE_ACTION, CUT_IT));
        }
        if self.is_whole(start_ms, end_ms) && self.bytes.len() <= MAX_BYTES {
            return Ok(Upload {
                bytes: self.bytes.clone(),
                kind: self.kind.clone(),
                duration_ms,
            });
        }
        let samples = self.part(start_ms, end_ms);
        if samples.is_empty() {
            return Err(refused(SAVE_ACTION, EMPTY));
        }
        let bytes = cut::encode(&samples).ok_or_else(|| refused(SAVE_ACTION, UNKNOWN))?;
        Ok(Upload {
            bytes,
            kind: CUT_TYPE.parse().expect("the type is valid"),
            duration_ms,
        })
    }

    fn is_whole(&self, start_ms: u64, end_ms: u64) -> bool {
        start_ms == 0 && end_ms >= self.duration_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(seconds: usize) -> Opened {
        Opened {
            bytes: vec![1, 2, 3],
            kind: mime::IMAGE_PNG,
            samples: vec![500; seconds * SAMPLE_RATE as usize * CHANNELS],
            duration_ms: seconds as u64 * 1000,
        }
    }

    #[test]
    fn only_a_changed_sound_is_encoded_again() {
        let sound = opened(2);
        assert_eq!(sound.upload(0, 2000).unwrap().bytes, [1, 2, 3]);
        let cut = sound.upload(500, 1500).unwrap();
        assert_eq!(cut.kind.essence_str(), CUT_TYPE);
        assert_eq!(cut.duration_ms, 1000);
    }

    #[test]
    fn a_long_recording_has_to_be_cut() {
        let sound = opened(20);
        assert!(sound.upload(0, 20_000).is_err());
        assert!(sound.upload(5_000, 5_000).is_err());
        assert!(sound.upload(4_000, 19_000).is_ok());
    }
}
