use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use kova_platform::fs;
use serde::{Deserialize, Serialize};

use crate::{
    Error,
    protection::{Protection, Sealed},
    storage::write_private,
};

const FILE: &str = "secrets.json";

pub(crate) type Secrets = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Saved {
    Sealed { sealed: Sealed },
    Plain { secrets: Secrets },
}

// Secrets in a file, which the app password encrypts when there is one.
pub(crate) struct SecretFile {
    root: PathBuf,
    protection: Protection,
}

impl SecretFile {
    pub fn new(root: &Path, protection: Protection) -> Self {
        Self {
            root: root.to_owned(),
            protection,
        }
    }

    pub fn read(&self) -> Result<Secrets, Error> {
        let bytes = match fs::read(self.root.join(FILE)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Secrets::new()),
            Err(error) => return Err(Error::Storage(error)),
        };
        match serde_json::from_slice(&bytes).map_err(Error::SessionFile)? {
            Saved::Plain { secrets } => Ok(secrets),
            Saved::Sealed { sealed } => {
                let plain = self.protection.open(&sealed).ok_or(Error::Refused {
                    action: "open the saved keys",
                    reason: "The app password is missing or wrong.",
                })?;
                serde_json::from_slice(&plain).map_err(Error::SessionFile)
            }
        }
    }

    pub fn write(&self, secrets: Secrets) -> Result<(), Error> {
        let plain = serde_json::to_vec(&secrets).map_err(Error::SessionFile)?;
        let saved = match self.protection.seal(&plain)? {
            Some(sealed) => Saved::Sealed { sealed },
            None => Saved::Plain { secrets },
        };
        let bytes = serde_json::to_vec(&saved).map_err(Error::SessionFile)?;
        fs::create_dir_all(&self.root).map_err(Error::Storage)?;
        write_private(&self.root.join(FILE), &bytes).map_err(Error::Storage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_app_password_seals_the_secrets_and_a_locked_file_stays_as_it_is() {
        let root = std::env::temp_dir().join(format!("kova-secrets-{}", std::process::id()));
        let protection = Protection::default();
        let file = SecretFile::new(&root, protection.clone());
        assert!(file.read().unwrap().is_empty());
        let secrets = Secrets::from([("klipy".to_owned(), "hidden".to_owned())]);
        file.write(secrets.clone()).unwrap();
        assert_eq!(file.read().unwrap(), secrets);

        protection.create(&root, "password".into()).await.unwrap();
        file.write(secrets.clone()).unwrap();
        let bytes = std::fs::read(root.join(FILE)).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("hidden"));

        protection.forget_key();
        assert!(file.read().is_err());
        assert!(protection.unlock(&root, "password".into()).await.unwrap());
        assert_eq!(file.read().unwrap(), secrets);
        std::fs::remove_dir_all(root).unwrap();
    }
}
