use kova_platform::fs;
use std::{
    io,
    path::{Path, PathBuf},
};

use matrix_sdk::{
    AuthSession,
    authentication::{matrix::MatrixSession, oauth::OAuthSession},
};
use serde::{Deserialize, Serialize};

use crate::{
    Error,
    folders::data_directory,
    protection::{Protection, Sealed},
    secrets::{self, SecretKind},
};

const ACCOUNTS_DIRECTORY: &str = "accounts";
const ACCOUNTS_FILE: &str = "accounts.json";
const SESSION_FILE: &str = "session.json";
const PICTURE_FILE: &str = "picture";
const STORE_DIRECTORY: &str = "store";
const PASSPHRASE_BYTES: usize = 32;
const ACCOUNT_ID_BYTES: usize = 8;
const LEGACY_ACCOUNT: &str = "default";
const PROTECT_ACTION: &str = "set the app password";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageProtection {
    Keyring,
    Password,
    None,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SavedSession {
    pub homeserver: String,
    pub passphrase: String,
    pub session: StoredSession,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum StoredSession {
    OAuth(OAuthSession),
    Matrix(MatrixSession),
}

impl StoredSession {
    pub fn user_id(&self) -> String {
        match self {
            Self::OAuth(session) => session.user.meta.user_id.to_string(),
            Self::Matrix(session) => session.meta.user_id.to_string(),
        }
    }

    pub fn from_auth(session: AuthSession) -> Option<Self> {
        match session {
            AuthSession::OAuth(session) => Some(Self::OAuth(*session)),
            AuthSession::Matrix(session) => Some(Self::Matrix(session)),
            _ => None,
        }
    }
}

impl From<StoredSession> for AuthSession {
    fn from(session: StoredSession) -> Self {
        match session {
            StoredSession::OAuth(session) => session.into(),
            StoredSession::Matrix(session) => session.into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct AccountRecord {
    pub id: String,
    pub user_id: String,
    pub homeserver: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct AccountList {
    pub accounts: Vec<AccountRecord>,
    pub active: Option<String>,
}

impl AccountList {
    pub fn add(&mut self, record: AccountRecord) -> Vec<String> {
        let replaced: Vec<String> = self
            .accounts
            .iter()
            .filter(|account| account.user_id == record.user_id && account.id != record.id)
            .map(|account| account.id.clone())
            .collect();
        self.accounts
            .retain(|account| account.id != record.id && !replaced.contains(&account.id));
        self.active = Some(record.id.clone());
        self.accounts.push(record);
        replaced
    }

    pub fn contains(&self, id: &str) -> bool {
        self.accounts.iter().any(|account| account.id == id)
    }

    pub fn with_avatar(&self, url: &str) -> Option<&AccountRecord> {
        self.accounts
            .iter()
            .find(|account| account.avatar.as_deref() == Some(url))
    }

    pub fn remove(&mut self, id: &str) {
        self.accounts.retain(|account| account.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.accounts.first().map(|account| account.id.clone());
        }
    }
}

pub(crate) struct Storage {
    root: PathBuf,
    protection: Protection,
}

#[derive(Clone)]
pub(crate) struct AccountStorage {
    id: String,
    root: PathBuf,
    protection: Protection,
}

#[derive(Serialize, Deserialize)]
struct SealedSession {
    sealed: Sealed,
}

impl Storage {
    pub fn new() -> Result<Self, Error> {
        let storage = Self {
            root: data_directory()?,
            protection: Protection::default(),
        };
        #[cfg(target_family = "wasm")]
        secrets::keep_in(storage.secret_file());
        Ok(storage)
    }

    #[cfg(target_family = "wasm")]
    fn secret_file(&self) -> secrets::SecretFile {
        secrets::SecretFile::new(&self.root, self.protection.clone())
    }

    pub fn account(&self, id: &str) -> AccountStorage {
        AccountStorage {
            id: id.to_string(),
            root: self.root.join(ACCOUNTS_DIRECTORY).join(id),
            protection: self.protection.clone(),
        }
    }

    pub fn new_account(&self) -> Result<AccountStorage, Error> {
        let mut bytes = [0u8; ACCOUNT_ID_BYTES];
        getrandom::fill(&mut bytes).map_err(Error::Random)?;
        Ok(self.account(&hex(&bytes)))
    }

    pub async fn accounts(&self) -> Result<AccountList, Error> {
        match fs::read(self.root.join(ACCOUNTS_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(Error::SessionFile),
            Err(error) if error.kind() == io::ErrorKind::NotFound => self.migrate_legacy().await,
            Err(error) => Err(Error::Storage(error)),
        }
    }

    pub fn save_accounts(&self, list: &AccountList) -> Result<(), Error> {
        let bytes = serde_json::to_vec(list).map_err(Error::SessionFile)?;
        fs::create_dir_all(&self.root).map_err(Error::Storage)?;
        write_private(&self.root.join(ACCOUNTS_FILE), &bytes).map_err(Error::Storage)
    }

    pub fn is_locked(&self) -> bool {
        self.protection.is_locked(&self.root)
    }

    pub async fn unlock(&self, password: String) -> Result<bool, Error> {
        self.protection.unlock(&self.root, password).await
    }

    pub async fn state(&self) -> StorageProtection {
        if secrets::are_available().await {
            StorageProtection::Keyring
        } else if Protection::exists(&self.root) {
            StorageProtection::Password
        } else {
            StorageProtection::None
        }
    }

    pub async fn protect(
        &self,
        accounts: &AccountList,
        password: Option<String>,
    ) -> Result<(), Error> {
        if password.is_some() && secrets::are_available().await {
            return Err(Error::Refused {
                action: PROTECT_ACTION,
                reason: "Your keyring already protects the login. No password is needed.",
            });
        }
        let mut sessions = Vec::new();
        for record in &accounts.accounts {
            let account = self.account(&record.id);
            if let Some(saved) = account.load().await? {
                sessions.push((account, saved));
            }
        }
        #[cfg(target_family = "wasm")]
        let keys = self.secret_file().read()?;
        let password = password.filter(|password| !password.is_empty());
        let removed = password.is_none();
        match password {
            Some(password) => self.protection.create(&self.root, password).await?,
            None => self.protection.forget_key(),
        }
        for (account, saved) in sessions {
            account.save(&saved).await?;
        }
        #[cfg(target_family = "wasm")]
        self.secret_file().write(keys)?;
        if removed {
            self.protection.remove(&self.root)?;
        }
        Ok(())
    }

    pub async fn forget_locked(&self) -> Result<(), Error> {
        for record in self.accounts().await?.accounts {
            self.account(&record.id).clear().await?;
        }
        self.save_accounts(&AccountList::default())?;
        #[cfg(target_family = "wasm")]
        self.secret_file().write(Default::default())?;
        self.protection.remove(&self.root)
    }

    async fn migrate_legacy(&self) -> Result<AccountList, Error> {
        let legacy_file = self.root.join(SESSION_FILE);
        let saved = match secrets::load(SecretKind::Session, LEGACY_ACCOUNT).await {
            Some(json) => serde_json::from_str::<SavedSession>(&json).ok(),
            None => fs::read(&legacy_file)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok()),
        };
        let Some(saved) = saved else {
            return Ok(AccountList::default());
        };
        let account = self.new_account()?;
        fs::create_dir_all(&account.root).map_err(Error::Storage)?;
        let legacy_store = self.root.join(STORE_DIRECTORY);
        if fs::exists(&legacy_store).unwrap_or_default() {
            fs::rename(&legacy_store, account.store_directory()).map_err(Error::Storage)?;
        }
        let record = AccountRecord {
            id: account.id.clone(),
            user_id: saved.session.user_id(),
            homeserver: saved.homeserver.clone(),
            name: None,
            avatar: None,
        };
        account.save(&saved).await?;
        secrets::delete(SecretKind::Session, LEGACY_ACCOUNT).await;
        remove(fs::remove_file(legacy_file))?;
        let mut list = AccountList::default();
        list.add(record);
        self.save_accounts(&list)?;
        Ok(list)
    }
}

impl AccountStorage {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn store_directory(&self) -> PathBuf {
        self.root.join(STORE_DIRECTORY)
    }

    pub async fn load(&self) -> Result<Option<SavedSession>, Error> {
        if let Some(json) = secrets::load(SecretKind::Session, &self.id).await {
            return serde_json::from_str(&json)
                .map(Some)
                .map_err(Error::SessionFile);
        }
        match fs::read(self.session_file()) {
            Ok(bytes) => {
                let bytes = match serde_json::from_slice::<SealedSession>(&bytes) {
                    Ok(SealedSession { sealed }) => {
                        self.protection.open(&sealed).ok_or(Error::Refused {
                            action: "open the saved login",
                            reason: "The app password is missing or wrong.",
                        })?
                    }
                    Err(_) => bytes,
                };
                serde_json::from_slice(&bytes)
                    .map(Some)
                    .map_err(Error::SessionFile)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::Storage(error)),
        }
    }

    pub async fn save(&self, saved: &SavedSession) -> Result<(), Error> {
        let json = serde_json::to_string(saved).map_err(Error::SessionFile)?;
        if secrets::store(SecretKind::Session, &self.id, &json).await {
            return remove(fs::remove_file(self.session_file()));
        }
        fs::create_dir_all(&self.root).map_err(Error::Storage)?;
        let bytes = match self.protection.seal(json.as_bytes())? {
            Some(sealed) => {
                serde_json::to_vec(&SealedSession { sealed }).map_err(Error::SessionFile)?
            }
            None => json.into_bytes(),
        };
        write_private(&self.session_file(), &bytes).map_err(Error::Storage)
    }

    pub async fn clear(&self) -> Result<(), Error> {
        secrets::delete(SecretKind::Session, &self.id).await;
        #[cfg(target_family = "wasm")]
        self.forget_recovery_key().await;
        #[cfg(target_family = "wasm")]
        kova_platform::page::remove_databases(&self.store_directory().to_string_lossy()).await;
        remove(fs::remove_dir_all(&self.root))
    }

    // A browser may belong to someone else, so nothing stays after logging out.
    #[cfg(target_family = "wasm")]
    async fn forget_recovery_key(&self) {
        if let Ok(Some(saved)) = self.load().await {
            secrets::delete(SecretKind::RecoveryKey, &saved.session.user_id()).await;
        }
    }

    pub fn picture(&self) -> Option<Vec<u8>> {
        fs::read(self.root.join(PICTURE_FILE)).ok()
    }

    pub fn save_picture(&self, bytes: Option<&[u8]>) -> Result<(), Error> {
        let path = self.root.join(PICTURE_FILE);
        match bytes {
            Some(bytes) => write_private(&path, bytes).map_err(Error::Storage),
            None => remove(fs::remove_file(path)),
        }
    }

    fn session_file(&self) -> PathBuf {
        self.root.join(SESSION_FILE)
    }
}

pub(crate) fn new_passphrase() -> Result<String, Error> {
    let mut bytes = [0u8; PASSPHRASE_BYTES];
    getrandom::fill(&mut bytes).map_err(Error::Random)?;
    Ok(hex(&bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn remove(result: io::Result<()>) -> Result<(), Error> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(Error::Storage(error)),
        _ => Ok(()),
    }
}

#[cfg(unix)]
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};

    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?
        .write_all(bytes)
}

#[cfg(not(unix))]
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, user_id: &str) -> AccountRecord {
        AccountRecord {
            id: id.into(),
            user_id: user_id.into(),
            homeserver: "http://localhost:8008".into(),
            name: None,
            avatar: None,
        }
    }

    #[test]
    fn adding_an_account_replaces_an_older_login_of_the_same_user() {
        let mut list = AccountList::default();
        list.add(record("a", "@alice:localhost"));
        list.add(record("b", "@bob:localhost"));
        let replaced = list.add(record("c", "@alice:localhost"));
        assert_eq!(replaced, vec!["a".to_string()]);
        let ids: Vec<&str> = list.accounts.iter().map(|account| &*account.id).collect();
        assert_eq!(ids, vec!["b", "c"]);
        assert_eq!(list.active.as_deref(), Some("c"));
        assert!(list.add(record("c", "@alice:localhost")).is_empty());
        assert_eq!(list.accounts.len(), 2);
    }

    #[test]
    fn removing_the_active_account_activates_another() {
        let mut list = AccountList::default();
        list.add(record("a", "@alice:localhost"));
        list.add(record("b", "@bob:localhost"));
        list.remove("b");
        assert_eq!(list.active.as_deref(), Some("a"));
        list.remove("a");
        assert_eq!(list.active, None);
    }
}
