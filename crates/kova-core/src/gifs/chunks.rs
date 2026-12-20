use serde::{Deserialize, Serialize};

use super::{
    library::{DEFAULT_TILE_SIZE, Favorite, Gif, GifLibrary},
    shared::Stamp,
};

pub(super) const FORMAT_VERSION: u32 = 1;
const CHUNK_BUDGET_BYTES: usize = 48 * 1024;
const ITEM_SEPARATOR_BYTES: usize = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Meta {
    #[serde(rename = "v")]
    pub version: u32,
    pub chunks: u32,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_tile_size")]
    pub size: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub nonce: u64,
}

impl Meta {
    pub fn stamp(&self) -> Option<Stamp> {
        self.updated_ms.map(|updated_ms| Stamp {
            updated_ms,
            nonce: self.nonce,
        })
    }
}

impl Default for Meta {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            chunks: 0,
            tags: Vec::new(),
            size: DEFAULT_TILE_SIZE,
            hidden: Vec::new(),
            updated_ms: None,
            nonce: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Chunk {
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Recent {
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Item {
    u: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    s: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    k: Option<String>,
    #[serde(default)]
    w: u32,
    #[serde(default)]
    h: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    o: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    t: Vec<u16>,
    #[serde(default, skip_serializing_if = "is_false")]
    x: bool,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Packed {
    pub meta: Meta,
    pub chunks: Vec<Chunk>,
    pub recent: Recent,
}

impl Item {
    fn new(gif: &Gif, order: u64, tags: &[u16]) -> Self {
        Self {
            u: gif.url.to_string(),
            s: (gif.src != gif.url).then(|| gif.src.to_string()),
            k: gif.klipy_slug.as_deref().map(str::to_string),
            w: gif.width,
            h: gif.height,
            o: order,
            t: tags.to_vec(),
            x: gif.unavailable,
        }
    }

    fn gif(&self) -> Gif {
        let url: std::sync::Arc<str> = self.u.as_str().into();
        Gif {
            src: self.s.as_deref().map_or_else(|| url.clone(), Into::into),
            url,
            width: self.w,
            height: self.h,
            klipy_slug: self.k.as_deref().map(Into::into),
            unavailable: self.x,
            encrypted: None,
        }
    }
}

pub(super) fn pack(library: &GifLibrary, stamp: Option<Stamp>) -> Packed {
    let mut chunks = vec![Chunk::default()];
    let mut used = 0;
    let synced = library
        .favorites()
        .iter()
        .filter(|favorite| favorite.gif.encrypted.is_none());
    for favorite in synced {
        let item = Item::new(&favorite.gif, favorite.order, &favorite.tags);
        let size = serde_json::to_vec(&item).map_or(0, |bytes| bytes.len()) + ITEM_SEPARATOR_BYTES;
        let current = chunks.last_mut().expect("chunks start with one entry");
        if used + size > CHUNK_BUDGET_BYTES && !current.items.is_empty() {
            chunks.push(Chunk::default());
            used = 0;
        }
        used += size;
        chunks
            .last_mut()
            .expect("chunks start with one entry")
            .items
            .push(item);
    }
    if chunks.last().is_some_and(|chunk| chunk.items.is_empty()) {
        chunks.pop();
    }
    Packed {
        meta: Meta {
            version: FORMAT_VERSION,
            chunks: chunks.len() as u32,
            tags: library.tags.iter().map(|tag| tag.to_string()).collect(),
            size: library.tile_size,
            hidden: library.hidden.clone(),
            updated_ms: stamp.map(|stamp| stamp.updated_ms),
            nonce: stamp.map_or(0, |stamp| stamp.nonce),
        },
        chunks,
        recent: Recent {
            items: library
                .recent
                .iter()
                .filter(|gif| gif.encrypted.is_none())
                .map(|gif| Item::new(gif, 0, &[]))
                .collect(),
        },
    }
}

pub(super) fn unpack(meta: &Meta, chunks: &[Option<Chunk>], recent: Option<&Recent>) -> GifLibrary {
    let favorites = chunks
        .iter()
        .take(meta.chunks as usize)
        .flatten()
        .flat_map(|chunk| &chunk.items)
        .map(|item| Favorite {
            gif: item.gif(),
            order: item.o,
            tags: item.t.clone(),
        })
        .collect();
    let mut library = GifLibrary::new(
        favorites,
        meta.tags.iter().map(|tag| tag.as_str().into()).collect(),
        recent
            .map(|recent| recent.items.iter().map(Item::gif).collect())
            .unwrap_or_default(),
        meta.size,
    );
    for tag in &meta.hidden {
        library.set_hidden(*tag, true);
    }
    library
}

fn default_tile_size() -> u16 {
    DEFAULT_TILE_SIZE
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifs::library::gif;

    fn library_with(count: usize) -> GifLibrary {
        let mut library = GifLibrary::default();
        let tag = library.create_tag("cats").expect("tag name is not empty");
        for index in 0..count {
            let url = format!("https://media.example.org/attachments/{index:020}/animation.gif");
            library.set_favorite(&gif(&url), true);
            if index % 3 == 0 {
                library.set_tag(tag, &[gif(&url)], true);
            }
        }
        library.push_recent(gif("https://media.example.org/recent.gif"));
        library.set_tile_size(240);
        library
    }

    #[test]
    fn chunks_stay_under_the_budget_and_round_trip() {
        let library = library_with(2000);
        let packed = pack(&library, None);
        assert!(packed.chunks.len() > 1);
        assert_eq!(packed.meta.chunks as usize, packed.chunks.len());
        for chunk in &packed.chunks {
            let bytes = serde_json::to_vec(chunk).expect("chunk serializes");
            assert!(bytes.len() <= CHUNK_BUDGET_BYTES + 64);
        }
        let chunks: Vec<Option<Chunk>> = packed.chunks.iter().cloned().map(Some).collect();
        assert_eq!(unpack(&packed.meta, &chunks, Some(&packed.recent)), library);
    }

    #[test]
    fn adding_a_favorite_only_changes_the_last_chunk() {
        let mut library = library_with(2000);
        let before = pack(&library, None);
        library.set_favorite(&gif("https://media.example.org/new.gif"), true);
        let after = pack(&library, None);
        let changed: Vec<usize> = (0..after.chunks.len())
            .filter(|index| before.chunks.get(*index) != Some(&after.chunks[*index]))
            .collect();
        assert_eq!(changed, [after.chunks.len() - 1]);
    }

    #[test]
    fn unpacking_ignores_missing_chunks_and_unknown_tags() {
        let meta = Meta {
            version: FORMAT_VERSION,
            chunks: 2,
            tags: vec!["cats".into()],
            size: 180,
            hidden: vec![0, 9],
            updated_ms: None,
            nonce: 0,
        };
        let chunk: Chunk =
            serde_json::from_str(r#"{"items":[{"u":"a","w":1,"h":2,"o":3,"t":[0,7]}]}"#)
                .expect("chunk parses");
        let library = unpack(&meta, &[Some(chunk), None], None);
        assert_eq!(library.favorites().len(), 1);
        assert_eq!(library.tags_of("a"), [0]);
        assert_eq!(&*library.favorites()[0].gif.src, "a");
        assert_eq!(library.hidden, [0]);
    }
}
