use matrix_sdk::{Client, encryption::secret_storage::SecretStore};
use sha2::{Digest, Sha256};

use crate::{Error, encryption};

const BUCKETS: u8 = 8;
const EMPTY: &str = "[]";

pub(crate) trait Contents {
    fn merge(&mut self, json: &str) -> bool;
    fn bucket(&self, bucket: u8) -> String;
}

pub(crate) struct Vault {
    prefix: &'static str,
    action: &'static str,
    known: [Option<String>; BUCKETS as usize],
}

impl Vault {
    pub fn new(prefix: &'static str, action: &'static str) -> Self {
        Self {
            prefix,
            action,
            known: Default::default(),
        }
    }

    pub async fn pull(
        client: &Client,
        prefix: &str,
        buckets: Vec<u8>,
    ) -> Option<Vec<(u8, String)>> {
        let store = open(client).await?;
        let mut pulled = Vec::new();
        for bucket in buckets {
            match store.get_secret(event_type(prefix, bucket)).await {
                Ok(Some(json)) => pulled.push((bucket, json)),
                Ok(None) => {}
                Err(_) => return None,
            }
        }
        Some(pulled)
    }

    pub fn received(&mut self, contents: &mut impl Contents, pulled: Vec<(u8, String)>) -> bool {
        let mut changed = false;
        for (bucket, json) in pulled {
            if let Some(known) = self.known.get_mut(usize::from(bucket))
                && known.as_ref() != Some(&json)
            {
                changed |= contents.merge(&json);
                *known = Some(json);
            }
        }
        changed
    }

    pub async fn push(
        &mut self,
        client: &Client,
        contents: &mut impl Contents,
    ) -> Result<bool, Error> {
        let waiting: Vec<u8> = all()
            .into_iter()
            .filter(|bucket| self.is_outdated(contents, *bucket))
            .collect();
        if waiting.is_empty() {
            return Ok(open(client).await.is_some());
        }
        let Some(pulled) = Self::pull(client, self.prefix, waiting.clone()).await else {
            return Ok(false);
        };
        self.received(contents, pulled);
        let Some(store) = open(client).await else {
            return Ok(false);
        };
        for bucket in waiting {
            if self.is_outdated(contents, bucket) {
                let json = contents.bucket(bucket);
                store
                    .put_secret(event_type(self.prefix, bucket), &json)
                    .await
                    .map_err(|error| Error::matrix(self.action)(&error))?;
                self.known[usize::from(bucket)] = Some(json);
            }
        }
        Ok(true)
    }

    fn is_outdated(&self, contents: &impl Contents, bucket: u8) -> bool {
        let json = contents.bucket(bucket);
        match &self.known[usize::from(bucket)] {
            Some(known) => *known != json,
            None => json != EMPTY,
        }
    }
}

pub(crate) fn all() -> Vec<u8> {
    (0..BUCKETS).collect()
}

pub(crate) fn bucket_of(key: &str) -> u8 {
    Sha256::digest(key.as_bytes())[0] % BUCKETS
}

pub(crate) fn bucket_of_type(prefix: &str, event_type: &str) -> Option<u8> {
    event_type.strip_prefix(prefix)?.parse().ok()
}

fn event_type(prefix: &str, bucket: u8) -> String {
    format!("{prefix}{bucket}")
}

async fn open(client: &Client) -> Option<SecretStore> {
    let key = encryption::saved_key(client).await?;
    client
        .encryption()
        .secret_storage()
        .open_secret_store(&key)
        .await
        .ok()
}
