use kova_platform::{clock::SystemTime, fs};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use sha2::{Digest, Sha256};

const CACHE_DIRECTORY: &str = "gifs";
const TEMPORARY_EXTENSION: &str = "part";
const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;
const WRITES_BETWEEN_PRUNES: usize = 32;

static WRITES: AtomicUsize = AtomicUsize::new(0);

fn directory() -> Option<PathBuf> {
    Some(crate::folders::cache_directory()?.join(CACHE_DIRECTORY))
}

fn file_name(url: &str) -> String {
    Sha256::digest(url.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) async fn read(url: &str) -> Option<Vec<u8>> {
    let path = directory()?.join(file_name(url));
    let bytes = kova_platform::async_fs::read(&path).await.ok()?;
    kova_platform::task::spawn_blocking(move || touch(&path));
    Some(bytes)
}

pub(super) async fn write(url: &str, bytes: Vec<u8>) {
    let Some(directory) = directory() else {
        return;
    };
    let name = file_name(url);
    let _ = kova_platform::task::spawn_blocking(move || {
        if fs::create_dir_all(&directory).is_err() {
            return;
        }
        let target = directory.join(&name);
        let partial = target.with_extension(TEMPORARY_EXTENSION);
        if fs::write(&partial, bytes).is_ok() && fs::rename(&partial, &target).is_err() {
            let _ = fs::remove_file(&partial);
        }
        if WRITES
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(WRITES_BETWEEN_PRUNES)
        {
            prune(&directory, MAX_CACHE_BYTES);
        }
    })
    .await;
}

fn touch(path: &Path) {
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

fn prune(directory: &Path, limit: u64) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            if !metadata.is_file() {
                return None;
            }
            Some((metadata.modified().ok()?, metadata.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    if total <= limit {
        return;
    }
    files.sort_by_key(|(modified, _, _)| *modified);
    for (_, size, path) in files {
        if total <= limit {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn names_are_stable_hashes_of_the_link() {
        assert_eq!(file_name("https://a"), file_name("https://a"));
        assert_ne!(file_name("https://a"), file_name("https://b"));
        assert_eq!(file_name("https://a").len(), 64);
    }

    #[test]
    fn pruning_removes_the_least_recently_used_files_first() {
        let directory = std::env::temp_dir().join(format!("gif-cache-test-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let now = SystemTime::now();
        for (index, name) in ["old", "middle", "new"].iter().enumerate() {
            let path = directory.join(name);
            fs::write(&path, [0u8; 10]).unwrap();
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(now - Duration::from_secs(100 - index as u64 * 10))
                .unwrap();
        }
        prune(&directory, 20);
        assert!(!directory.join("old").exists());
        assert!(directory.join("middle").exists());
        assert!(directory.join("new").exists());
        fs::remove_dir_all(&directory).unwrap();
    }
}
