use std::collections::BTreeMap;

use matrix_sdk::{
    Client,
    ruma::events::room::{EncryptedFile, MediaSource},
};
use serde::{Deserialize, Serialize};

use crate::{Error, MediaRef, clock, vault};

use super::{Gif, library::GifLibrary};

const STORE_KEY: &[u8] = b"dev.kova.gifs.encrypted";
pub(super) const VAULT_PREFIX: &str = "dev.kova.gifs.encrypted.";
pub(super) const SYNC_ACTION: &str = "sync your GIFs";
const SAVE_ACTION: &str = "save your GIFs";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Entry {
    #[serde(default)]
    url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<Box<EncryptedFile>>,
    width: u32,
    height: u32,
    order: u64,
    tags: Vec<String>,
    #[serde(default)]
    changed_ms: u64,
}

impl Entry {
    fn is_same(&self, other: &Self) -> bool {
        let details = |entry: &Self| (entry.width, entry.height, entry.order);
        self.file.is_some() == other.file.is_some()
            && details(self) == details(other)
            && self.tags == other.tags
    }
}

#[derive(Default)]
pub(super) struct PrivateGifs(BTreeMap<String, Entry>);

impl PrivateGifs {
    pub async fn load(client: &Client) -> Self {
        let entries: Vec<Entry> = client
            .state_store()
            .get_custom_value(STORE_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut gifs = Self::default();
        gifs.merge(entries);
        gifs
    }

    pub async fn save(&self, client: &Client) -> Result<(), Error> {
        let entries: Vec<&Entry> = self.0.values().collect();
        let bytes =
            serde_json::to_vec(&entries).map_err(|error| Error::matrix(SAVE_ACTION)(&error))?;
        client
            .state_store()
            .set_custom_value(STORE_KEY, bytes)
            .await
            .map(drop)
            .map_err(|error| Error::matrix(SAVE_ACTION)(&error))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn entries(&self, wanted: impl Fn(&str) -> bool) -> Vec<&Entry> {
        self.0
            .iter()
            .filter(|(url, _)| wanted(url))
            .map(|(_, entry)| entry)
            .collect()
    }

    pub fn merge(&mut self, entries: Vec<Entry>) -> bool {
        let mut changed = false;
        for mut entry in entries {
            if let Some(file) = &entry.file
                && entry.url.is_empty()
            {
                entry.url = file.url.to_string();
            }
            let newer = self
                .0
                .get(&entry.url)
                .is_none_or(|known| entry.changed_ms > known.changed_ms);
            if newer && !entry.url.is_empty() {
                self.0.insert(entry.url.clone(), entry);
                changed = true;
            }
        }
        changed
    }

    pub fn observe(&mut self, library: &GifLibrary) -> bool {
        let current = taken(library);
        let now = clock::now_ms();
        let mut changed = false;
        for entry in self.0.values_mut() {
            if entry.file.is_some() && !current.contains_key(&entry.url) {
                entry.file = None;
                entry.tags.clear();
                entry.changed_ms = now.max(entry.changed_ms + 1);
                changed = true;
            }
        }
        for (url, mut entry) in current {
            let known = self.0.get(&url);
            if let Some(known) = known {
                let unknown_here = known
                    .tags
                    .iter()
                    .filter(|tag| library.find_tag(tag).is_none());
                entry.tags.extend(unknown_here.cloned());
            }
            if known.is_some_and(|known| known.is_same(&entry)) {
                continue;
            }
            entry.changed_ms = now.max(known.map_or(0, |known| known.changed_ms + 1));
            self.0.insert(url, entry);
            changed = true;
        }
        changed
    }

    pub fn put(&self, library: &mut GifLibrary, synced: bool) {
        library.remove_encrypted();
        for entry in self.0.values() {
            let Some(file) = &entry.file else {
                continue;
            };
            let media = MediaRef::new(&MediaSource::Encrypted(file.clone()));
            let gif = Gif::encrypted(media, entry.width, entry.height, synced);
            library.insert_favorite(gif.clone(), Some(entry.order));
            for tag in &entry.tags {
                if let Some(tag) = library.find_tag(tag) {
                    library.set_tag(tag, std::slice::from_ref(&gif), true);
                }
            }
        }
    }
}

impl vault::Contents for PrivateGifs {
    fn merge(&mut self, json: &str) -> bool {
        Self::merge(self, serde_json::from_str(json).unwrap_or_default())
    }

    fn bucket(&self, bucket: u8) -> String {
        let entries = self.entries(|url| vault::bucket_of(url) == bucket);
        serde_json::to_string(&entries).expect("entries serialize")
    }
}

fn taken(library: &GifLibrary) -> BTreeMap<String, Entry> {
    library
        .favorites()
        .iter()
        .filter_map(|favorite| {
            let MediaSource::Encrypted(file) = &favorite.gif.encrypted.as_ref()?.media.source
            else {
                return None;
            };
            let url = favorite.gif.url.to_string();
            let entry = Entry {
                url: url.clone(),
                file: Some(file.clone()),
                width: favorite.gif.width,
                height: favorite.gif.height,
                order: favorite.order,
                tags: favorite
                    .tags
                    .iter()
                    .map(|tag| library.tags[usize::from(*tag)].to_string())
                    .collect(),
                changed_ms: 0,
            };
            Some((url, entry))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::serde::Raw;

    use super::{
        super::chunks::{pack, unpack},
        *,
    };

    const SECRET: &str = "aWF6-32KGYaC3A_FEUCk1Bt0JA37zP0wrStgmdCaW-0";

    fn encrypted() -> Gif {
        let file = serde_json::json!({
            "url": "mxc://localhost/secret", "v": "v2", "iv": "w+sE15fzSc0AAAAAAAAAAA",
            "key": { "kty": "oct", "key_ops": ["encrypt", "decrypt"], "alg": "A256CTR",
                "k": SECRET, "ext": true },
            "hashes": { "sha256": "fdSLu/YkRx3Wyh3KQabP3rd6+SFiKg5lsJZQHtkSAYA" },
        });
        let file: Box<EncryptedFile> = Raw::new(&file).unwrap().deserialize_as_unchecked().unwrap();
        Gif::encrypted(MediaRef::new(&MediaSource::Encrypted(file)), 10, 20, false)
    }

    #[test]
    fn encrypted_favorites_never_reach_the_synced_library() {
        let mut library = GifLibrary::default();
        library.set_favorite(&super::super::library::gif("https://a"), true);
        library.set_favorite(&encrypted(), true);
        library.push_recent(encrypted());
        let tag = library.create_tag("cats").unwrap();
        library.set_tag(tag, &[encrypted()], true);
        let synced = pack(&library, None);
        let text = serde_json::to_string(&synced).unwrap();
        assert!(!text.contains(SECRET) && !text.contains("mxc://localhost/secret"));

        let chunks: Vec<_> = synced.chunks.into_iter().map(Some).collect();
        let mut restored = unpack(&synced.meta, &chunks, Some(&synced.recent));
        assert_eq!(restored.favorites().len(), 1);
        let mut private = PrivateGifs::default();
        assert!(private.observe(&library));
        assert!(!private.observe(&library));
        private.put(&mut restored, false);
        let favorite = restored.favorite("mxc://localhost/secret").unwrap();
        assert!(favorite.gif.is_on_this_device_only());
        assert_eq!(favorite.tags, [tag]);
        assert_eq!(restored.favorites().len(), 2);
    }

    #[test]
    fn the_last_change_of_each_gif_wins_also_when_it_was_removed() {
        let mut library = GifLibrary::default();
        library.set_favorite(&encrypted(), true);
        let mut here = PrivateGifs::default();
        here.observe(&library);
        let mut there = PrivateGifs::default();
        assert!(there.merge(here.entries(|_| true).into_iter().cloned().collect()));
        assert!(!there.merge(here.entries(|_| true).into_iter().cloned().collect()));

        there.observe(&GifLibrary::default());
        let removed: Vec<Entry> = there.entries(|_| true).into_iter().cloned().collect();
        assert!(!serde_json::to_string(&removed).unwrap().contains(SECRET));
        assert!(here.merge(removed.clone()));
        here.put(&mut library, true);
        assert!(library.favorites().is_empty());

        library.set_favorite(&encrypted(), true);
        assert!(here.observe(&library));
        assert!(!here.merge(removed));
        here.put(&mut library, true);
        assert!(!library.favorites()[0].gif.is_on_this_device_only());
    }
}
