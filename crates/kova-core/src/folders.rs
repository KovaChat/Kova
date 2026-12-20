#[cfg(feature = "mobile")]
use std::sync::OnceLock;

use std::path::PathBuf;

use crate::Error;

#[cfg(not(feature = "mobile"))]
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

#[cfg(not(feature = "mobile"))]
pub fn data_directory() -> Result<PathBuf, Error> {
    Ok(dirs::data_dir()
        .ok_or(Error::NoDataDirectory)?
        .join(APP_DIRECTORY))
}

#[cfg(not(feature = "mobile"))]
pub(crate) fn cache_directory() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join(APP_DIRECTORY))
}
