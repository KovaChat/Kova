use std::hash::{DefaultHasher, Hash, Hasher};

use matrix_sdk::{
    Client,
    ruma::{
        events::{AnyGlobalAccountDataEvent, GlobalAccountDataEventType},
        serde::Raw,
    },
};
use rustc_hash::FxHashSet;
use serde::{Serialize, de::DeserializeOwned};

use crate::Error;

use super::{
    chunks::{Chunk, Meta, Packed, Recent, unpack},
    library::GifLibrary,
    shared::Stamp,
};

const PREFIX: &str = "dev.kova.gifs.";
const META_TYPE: &str = "dev.kova.gifs.meta";
const RECENT_TYPE: &str = "dev.kova.gifs.recent";
const CHUNK_PREFIX: &str = "dev.kova.gifs.chunk.";

#[derive(Default)]
pub(super) struct Remote {
    meta: Meta,
    chunks: Vec<Option<Chunk>>,
    recent: Recent,
    echoes: FxHashSet<u64>,
}

impl Remote {
    pub async fn load(client: &Client) -> Result<Self, Error> {
        let meta: Meta = read(client, META_TYPE).await?.unwrap_or_default();
        let mut chunks = Vec::with_capacity(meta.chunks as usize);
        for index in 0..meta.chunks {
            chunks.push(read(client, &chunk_type(index)).await?);
        }
        let recent = read(client, RECENT_TYPE).await?.unwrap_or_default();
        Ok(Self {
            meta,
            chunks,
            recent,
            echoes: FxHashSet::default(),
        })
    }

    pub fn library(&self) -> GifLibrary {
        unpack(&self.meta, &self.chunks, Some(&self.recent))
    }

    pub fn stamp(&self) -> Option<Stamp> {
        self.meta.stamp()
    }

    pub fn apply(&mut self, event: &Raw<AnyGlobalAccountDataEvent>) -> bool {
        let Ok(Some(event_type)) = event.get_field::<String>("type") else {
            return false;
        };
        if !event_type.starts_with(PREFIX) {
            return false;
        }
        let Ok(Some(content)) = event.get_field::<serde_json::Value>("content") else {
            return false;
        };
        if self.echoes.contains(&fingerprint(&event_type, &content)) {
            return false;
        }
        if event_type == META_TYPE {
            replace(&mut self.meta, content)
        } else if event_type == RECENT_TYPE {
            replace(&mut self.recent, content)
        } else if let Some(index) = event_type
            .strip_prefix(CHUNK_PREFIX)
            .and_then(|index| index.parse::<usize>().ok())
        {
            if self.chunks.len() <= index {
                self.chunks.resize(index + 1, None);
            }
            let mut chunk = self.chunks[index].clone().unwrap_or_default();
            let changed = replace(&mut chunk, content);
            self.chunks[index] = Some(chunk);
            changed
        } else {
            false
        }
    }

    pub async fn write(&mut self, client: &Client, packed: Packed) -> Result<(), Error> {
        for (index, chunk) in packed.chunks.into_iter().enumerate() {
            if self.chunks.get(index).and_then(Option::as_ref) != Some(&chunk) {
                self.put(client, &chunk_type(index as u32), &chunk).await?;
                if self.chunks.len() <= index {
                    self.chunks.resize(index + 1, None);
                }
                self.chunks[index] = Some(chunk);
            }
        }
        let stale = packed.meta.chunks as usize..self.chunks.len();
        for index in stale {
            if self.chunks[index]
                .as_ref()
                .is_some_and(|chunk| !chunk.items.is_empty())
            {
                let empty = Chunk::default();
                self.put(client, &chunk_type(index as u32), &empty).await?;
                self.chunks[index] = Some(empty);
            }
        }
        if self.recent != packed.recent {
            self.put(client, RECENT_TYPE, &packed.recent).await?;
            self.recent = packed.recent;
        }
        if self.meta != packed.meta {
            self.put(client, META_TYPE, &packed.meta).await?;
            self.meta = packed.meta;
        }
        Ok(())
    }

    async fn put<T: Serialize>(
        &mut self,
        client: &Client,
        event_type: &str,
        content: &T,
    ) -> Result<(), Error> {
        let value = serde_json::to_value(content)
            .map_err(|error| Error::matrix("save your GIFs")(&error))?;
        self.echoes.insert(fingerprint(event_type, &value));
        let raw = Raw::new(&value).map_err(|error| Error::matrix("save your GIFs")(&error))?;
        client
            .account()
            .set_account_data_raw(event_type.into(), raw.cast_unchecked())
            .await
            .map(drop)
            .map_err(|error| Error::matrix("save your GIFs")(&error))
    }
}

async fn read<T: DeserializeOwned>(client: &Client, event_type: &str) -> Result<Option<T>, Error> {
    let account = client.account();
    let kind = GlobalAccountDataEventType::from(event_type);
    let stored = account
        .account_data_raw(kind.clone())
        .await
        .map_err(|error| Error::matrix("load your GIFs")(&error))?;
    let raw = match stored {
        Some(raw) => Some(raw),
        None => account
            .fetch_account_data(kind)
            .await
            .map_err(|error| Error::matrix("load your GIFs")(&error))?,
    };
    Ok(raw.and_then(|raw| raw.deserialize_as_unchecked().ok()))
}

fn replace<T: DeserializeOwned + PartialEq>(current: &mut T, content: serde_json::Value) -> bool {
    match serde_json::from_value::<T>(content) {
        Ok(next) if next != *current => {
            *current = next;
            true
        }
        _ => false,
    }
}

fn chunk_type(index: u32) -> String {
    format!("{CHUNK_PREFIX}{index}")
}

fn fingerprint(event_type: &str, content: &serde_json::Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    event_type.hash(&mut hasher);
    content.to_string().hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(event_type: &str, content: serde_json::Value) -> Raw<AnyGlobalAccountDataEvent> {
        Raw::new(&serde_json::json!({ "type": event_type, "content": content }))
            .expect("event serializes")
            .cast_unchecked()
    }

    #[test]
    fn remote_updates_apply_once_and_ignore_other_types() {
        let mut remote = Remote::default();
        let chunk = serde_json::json!({ "items": [{ "u": "a", "o": 1 }] });
        assert!(remote.apply(&event(&chunk_type(0), chunk.clone())));
        assert!(!remote.apply(&event(&chunk_type(0), chunk)));
        assert!(!remote.apply(&event("m.direct", serde_json::json!({}))));
        let meta = serde_json::json!({ "v": 1, "chunks": 1, "tags": [] });
        assert!(remote.apply(&event(META_TYPE, meta)));
        assert_eq!(remote.library().favorites().len(), 1);
    }

    #[test]
    fn echoes_of_own_writes_are_ignored() {
        let mut remote = Remote::default();
        let content = serde_json::json!({ "items": [{ "u": "b", "o": 2 }] });
        remote.echoes.insert(fingerprint(RECENT_TYPE, &content));
        assert!(!remote.apply(&event(RECENT_TYPE, content)));
    }
}
