use kova_platform::fs;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, aead::Aead};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Error, storage::write_private};

const FILE: &str = "protection.json";
const SALT_BYTES: usize = 16;
const NONCE_BYTES: usize = 24;
const KEY_BYTES: usize = 32;
const MEMORY_KIB: u32 = 64 * 1024;
const PASSES: u32 = 3;
const LANES: u32 = 1;
const TEMPORARY_EXTENSION: &str = "tmp";

type Key = Zeroizing<[u8; KEY_BYTES]>;

#[derive(Serialize, Deserialize)]
struct Header {
    salt: Vec<u8>,
    memory_kib: u32,
    passes: u32,
    lanes: u32,
    key: Sealed,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Sealed {
    nonce: Vec<u8>,
    data: Vec<u8>,
}

#[derive(Clone, Default)]
pub(crate) struct Protection(Arc<Mutex<Option<Key>>>);

impl Protection {
    pub fn exists(root: &Path) -> bool {
        kova_platform::fs::exists(path(root)).unwrap_or_default()
    }

    pub fn is_locked(&self, root: &Path) -> bool {
        Self::exists(root) && self.key().is_none()
    }

    pub async fn unlock(&self, root: &Path, password: String) -> Result<bool, Error> {
        let bytes = fs::read(path(root)).map_err(Error::Storage)?;
        let header: Header = serde_json::from_slice(&bytes).map_err(Error::SessionFile)?;
        let params = (header.memory_kib, header.passes, header.lanes);
        let outer = derive(password, header.salt, params).await?;
        let Some(key) = open(&outer, &header.key) else {
            return Ok(false);
        };
        let mut unlocked = Key::default();
        if key.len() != KEY_BYTES {
            return Ok(false);
        }
        unlocked.copy_from_slice(&key);
        self.set(Some(unlocked));
        Ok(true)
    }

    pub async fn create(&self, root: &Path, password: String) -> Result<(), Error> {
        let salt = random::<SALT_BYTES>()?.to_vec();
        let params = (MEMORY_KIB, PASSES, LANES);
        let outer = derive(password, salt.clone(), params).await?;
        let key = match self.key() {
            Some(key) => key,
            None => Key::new(random()?),
        };
        let header = Header {
            salt,
            memory_kib: MEMORY_KIB,
            passes: PASSES,
            lanes: LANES,
            key: seal(&outer, key.as_slice())?,
        };
        let bytes = serde_json::to_vec(&header).map_err(Error::SessionFile)?;
        let temporary = path(root).with_extension(TEMPORARY_EXTENSION);
        fs::create_dir_all(root).map_err(Error::Storage)?;
        write_private(&temporary, &bytes).map_err(Error::Storage)?;
        fs::rename(&temporary, path(root)).map_err(Error::Storage)?;
        self.set(Some(key));
        Ok(())
    }

    pub fn forget_key(&self) {
        self.set(None);
    }

    pub fn remove(&self, root: &Path) -> Result<(), Error> {
        self.forget_key();
        match fs::remove_file(path(root)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::Storage(error)),
            _ => Ok(()),
        }
    }

    pub fn seal(&self, plain: &[u8]) -> Result<Option<Sealed>, Error> {
        self.key().map(|key| seal(&key, plain)).transpose()
    }

    pub fn open(&self, sealed: &Sealed) -> Option<Vec<u8>> {
        open(&self.key()?, sealed)
    }

    fn key(&self) -> Option<Key> {
        self.0
            .lock()
            .expect("protection lock is not poisoned")
            .clone()
    }

    fn set(&self, key: Option<Key>) {
        *self.0.lock().expect("protection lock is not poisoned") = key;
    }
}

fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}

async fn derive(
    password: String,
    salt: Vec<u8>,
    (memory_kib, passes, lanes): (u32, u32, u32),
) -> Result<Key, Error> {
    let password = Zeroizing::new(password);
    let failed = |error: argon2::Error| Error::Storage(io::Error::other(error.to_string()));
    let params = Params::new(memory_kib, passes, lanes, Some(KEY_BYTES)).map_err(failed)?;
    kova_platform::task::spawn_blocking(move || {
        let mut key = Key::default();
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &salt, key.as_mut_slice())
            .map_err(failed)?;
        Ok(key)
    })
    .await
    .map_err(|error| Error::Storage(io::Error::other(error)))?
}

fn seal(key: &Key, plain: &[u8]) -> Result<Sealed, Error> {
    let nonce = random::<NONCE_BYTES>()?;
    let data = XChaCha20Poly1305::new((&**key).into())
        .encrypt((&nonce).into(), plain)
        .map_err(|error| Error::Storage(io::Error::other(error.to_string())))?;
    Ok(Sealed {
        nonce: nonce.to_vec(),
        data,
    })
}

fn open(key: &Key, sealed: &Sealed) -> Option<Vec<u8>> {
    let nonce: [u8; NONCE_BYTES] = sealed.nonce.as_slice().try_into().ok()?;
    XChaCha20Poly1305::new((&**key).into())
        .decrypt((&nonce).into(), sealed.data.as_slice())
        .ok()
}

fn random<const LENGTH: usize>() -> Result<[u8; LENGTH], Error> {
    let mut bytes = [0; LENGTH];
    getrandom::fill(&mut bytes).map_err(Error::Random)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_right_password_opens_what_was_sealed() {
        let root = std::env::temp_dir().join(format!("kova-protection-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let first = Protection::default();
        assert!(!first.is_locked(&root));
        assert!(first.seal(b"token").unwrap().is_none());
        first.create(&root, "horse".into()).await.unwrap();
        let sealed = first.seal(b"token").unwrap().unwrap();
        assert!(!sealed.data.windows(5).any(|window| window == b"token"));

        let next = Protection::default();
        assert!(next.is_locked(&root));
        assert!(next.open(&sealed).is_none());
        assert!(!next.unlock(&root, "Horse".into()).await.unwrap());
        assert!(next.is_locked(&root));
        assert!(next.unlock(&root, "horse".into()).await.unwrap());
        assert_eq!(next.open(&sealed).unwrap(), b"token");

        next.create(&root, "battery".into()).await.unwrap();
        let changed = Protection::default();
        assert!(!changed.unlock(&root, "horse".into()).await.unwrap());
        assert!(changed.unlock(&root, "battery".into()).await.unwrap());
        assert_eq!(changed.open(&sealed).unwrap(), b"token");

        next.remove(&root).unwrap();
        assert!(!Protection::default().is_locked(&root));
        fs::remove_dir_all(root).unwrap();
    }
}
