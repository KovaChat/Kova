use kova_platform::clock::{SystemTime, UNIX_EPOCH};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;

use super::{
    chunks::{Packed, unpack},
    library::GifLibrary,
};

const FILE_NAME: &str = "gifs.json";
const TEMPORARY_EXTENSION: &str = "json.tmp";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) struct Stamp {
    pub updated_ms: u64,
    pub nonce: u64,
}

impl Stamp {
    pub fn after(previous: Option<Self>) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as u64);
        let floor = previous.map_or(0, |previous| previous.updated_ms + 1);
        Self {
            updated_ms: now.max(floor),
            nonce: getrandom::u64().unwrap_or_default(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Local,
    Remote(Option<Stamp>),
    Same,
}

pub(super) fn choose(local: Option<Stamp>, remote: Option<Stamp>, remote_empty: bool) -> Choice {
    match (local, remote) {
        (None, Some(remote)) => Choice::Remote(Some(remote)),
        (None, None) => Choice::Remote((!remote_empty).then(Stamp::default)),
        (Some(_), None) => Choice::Local,
        (Some(local), Some(remote)) if remote > local => Choice::Remote(Some(remote)),
        (Some(local), Some(remote)) if remote < local => Choice::Local,
        _ => Choice::Same,
    }
}

pub(super) fn path() -> Option<PathBuf> {
    crate::folders::data_directory()
        .ok()
        .map(|directory| directory.join(FILE_NAME))
}

pub(super) async fn load(path: &Path) -> Option<(GifLibrary, Stamp)> {
    let bytes = kova_platform::async_fs::read(path).await.ok()?;
    let packed: Packed = serde_json::from_slice(&bytes).ok()?;
    let stamp = packed.meta.stamp()?;
    let chunks: Vec<_> = packed.chunks.into_iter().map(Some).collect();
    Some((unpack(&packed.meta, &chunks, Some(&packed.recent)), stamp))
}

pub(super) async fn save(path: &Path, packed: &Packed) -> Result<(), Error> {
    let bytes = serde_json::to_vec(packed).map_err(|error| Error::Storage(error.into()))?;
    if let Some(directory) = path.parent() {
        kova_platform::async_fs::create_dir_all(directory)
            .await
            .map_err(Error::Storage)?;
    }
    let temporary = path.with_extension(TEMPORARY_EXTENSION);
    kova_platform::async_fs::write(&temporary, bytes)
        .await
        .map_err(Error::Storage)?;
    kova_platform::async_fs::rename(&temporary, path)
        .await
        .map_err(Error::Storage)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(updated_ms: u64, nonce: u64) -> Option<Stamp> {
        Some(Stamp { updated_ms, nonce })
    }

    #[test]
    fn the_newer_library_wins_and_the_nonce_breaks_ties() {
        assert_eq!(
            choose(stamp(5, 0), stamp(9, 0), false),
            Choice::Remote(stamp(9, 0))
        );
        assert_eq!(choose(stamp(9, 0), stamp(5, 0), false), Choice::Local);
        assert_eq!(choose(stamp(5, 2), stamp(5, 1), false), Choice::Local);
        assert_eq!(
            choose(stamp(5, 1), stamp(5, 2), true),
            Choice::Remote(stamp(5, 2))
        );
        assert_eq!(choose(stamp(5, 1), stamp(5, 1), false), Choice::Same);
    }

    #[test]
    fn migration_adopts_the_first_old_library_and_mirrors_it_to_the_others() {
        assert_eq!(
            choose(None, None, false),
            Choice::Remote(Some(Stamp::default()))
        );
        assert_eq!(choose(None, None, true), Choice::Remote(None));
        assert_eq!(choose(Some(Stamp::default()), None, false), Choice::Local);
        assert_eq!(choose(stamp(5, 1), None, false), Choice::Local);
        assert_eq!(
            choose(Some(Stamp::default()), stamp(1, 0), true),
            Choice::Remote(stamp(1, 0))
        );
    }

    #[test]
    fn new_stamps_never_go_back_in_time() {
        let future = Stamp {
            updated_ms: u64::MAX / 2,
            nonce: 0,
        };
        assert_eq!(Stamp::after(Some(future)).updated_ms, future.updated_ms + 1);
        assert!(Stamp::after(None).updated_ms > 0);
    }
}
