#[cfg(feature = "mobile")]
use std::sync::OnceLock;

use std::path::PathBuf;

use crate::Error;

#[cfg(not(any(feature = "mobile", target_family = "wasm")))]
const APP_DIRECTORY: &str = "kova";

#[cfg(feature = "mobile")]
static FOLDERS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

#[cfg(feature = "mobile")]
pub fn set(data: PathBuf, cache: PathBuf) {
    let _ = FOLDERS.set((data, cache));
}

#[cfg(feature = "mobile")]
pub fn data_directory() -> Result<PathBuf, Error> {
    let (data, _) = FOLDERS.get().ok_or(Error::NoDataDirectory)?;
    Ok(data.clone())
}

#[cfg(feature = "mobile")]
pub(crate) fn cache_directory() -> Option<PathBuf> {
    FOLDERS.get().map(|(_, cache)| cache.clone())
}

#[cfg(not(any(feature = "mobile", target_family = "wasm")))]
pub fn data_directory() -> Result<PathBuf, Error> {
    Ok(dirs::data_dir()
        .ok_or(Error::NoDataDirectory)?
        .join(APP_DIRECTORY))
}

#[cfg(not(any(feature = "mobile", target_family = "wasm")))]
pub(crate) fn cache_directory() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join(APP_DIRECTORY))
}

#[cfg(target_family = "wasm")]
pub fn data_directory() -> Result<PathBuf, Error> {
    Ok(kova_platform::fs::KEPT.into())
}

/// For files that matter only while the app runs.
#[cfg(target_family = "wasm")]
pub(crate) fn passing_directory() -> Result<PathBuf, Error> {
    Ok("/passing".into())
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn passing_directory() -> Result<PathBuf, Error> {
    data_directory()
}

// The browser already keeps what it loaded.
#[cfg(target_family = "wasm")]
pub(crate) fn cache_directory() -> Option<PathBuf> {
    None
}
