mod filter;
mod gif;
mod tags;

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::MediaRef;

pub use filter::Collection;
#[cfg(test)]
pub(crate) use gif::gif;
pub use gif::{EncryptedGif, Gif};

pub const MIN_TILE_SIZE: u16 = 100;
pub const MAX_TILE_SIZE: u16 = 320;
pub(crate) const DEFAULT_TILE_SIZE: u16 = 180;
pub(crate) const MAX_RECENT: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub gif: Gif,
    pub order: u64,
    pub tags: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GifLibrary {
    favorites: Vec<Favorite>,
    pub tags: Vec<Arc<str>>,
    pub recent: Vec<Gif>,
    pub tile_size: u16,
    pub(crate) hidden: Vec<u16>,
    index: FxHashMap<Arc<str>, usize>,
}

impl Default for GifLibrary {
    fn default() -> Self {
        Self::new(Vec::new(), Vec::new(), Vec::new(), DEFAULT_TILE_SIZE)
    }
}

impl GifLibrary {
    pub(crate) fn new(
        mut favorites: Vec<Favorite>,
        tags: Vec<Arc<str>>,
        recent: Vec<Gif>,
        tile_size: u16,
    ) -> Self {
        favorites.sort_by_key(|favorite| favorite.order);
        let mut library = Self {
            favorites: Vec::with_capacity(favorites.len()),
            tags,
            recent: Vec::new(),
            tile_size: tile_size.clamp(MIN_TILE_SIZE, MAX_TILE_SIZE),
            hidden: Vec::new(),
            index: FxHashMap::default(),
        };
        let tag_count = library.tags.len();
        for mut favorite in favorites {
            if library.index.contains_key(&favorite.gif.url) {
                continue;
            }
            favorite.tags.retain(|tag| usize::from(*tag) < tag_count);
            favorite.tags.dedup();
            library
                .index
                .insert(favorite.gif.url.clone(), library.favorites.len());
            library.favorites.push(favorite);
        }
        for gif in recent.into_iter().rev() {
            library.push_recent(gif);
        }
        library
    }

    pub fn favorites(&self) -> &[Favorite] {
        &self.favorites
    }

    pub fn favorite(&self, url: &str) -> Option<&Favorite> {
        self.index.get(url).map(|index| &self.favorites[*index])
    }

    pub(crate) fn encrypted_media(&self, src: &str) -> Option<MediaRef> {
        self.favorite(src)
            .map(|favorite| &favorite.gif)
            .or_else(|| self.recent.iter().find(|gif| &*gif.url == src))?
            .encrypted
            .as_ref()
            .map(|encrypted| encrypted.media.clone())
    }

    pub(crate) fn set_favorite(&mut self, gif: &Gif, favorite: bool) {
        match (self.index.get(&gif.url).copied(), favorite) {
            (None, true) => self.insert_favorite(gif.clone(), None),
            (Some(index), false) => {
                self.favorites.remove(index);
                self.reindex();
            }
            _ => {}
        }
    }

    pub(crate) fn remove_encrypted(&mut self) {
        self.favorites
            .retain(|favorite| favorite.gif.encrypted.is_none());
        self.reindex();
    }

    pub(crate) fn insert_favorite(&mut self, gif: Gif, order: Option<u64>) {
        if self.index.contains_key(&gif.url) {
            return;
        }
        let next = self.favorites.last().map_or(0, |last| last.order + 1);
        let order = order.unwrap_or(next);
        let position = self
            .favorites
            .partition_point(|favorite| favorite.order <= order);
        self.favorites.insert(
            position,
            Favorite {
                gif,
                order,
                tags: Vec::new(),
            },
        );
        self.reindex();
    }

    pub(crate) fn update_gif(&mut self, url: &str, update: impl Fn(&mut Gif)) {
        if let Some(index) = self.index.get(url) {
            update(&mut self.favorites[*index].gif);
        }
        for gif in self.recent.iter_mut().filter(|gif| &*gif.url == url) {
            update(gif);
        }
    }

    pub(crate) fn push_recent(&mut self, gif: Gif) {
        self.recent.retain(|existing| existing.url != gif.url);
        self.recent.insert(0, gif);
        self.recent.truncate(MAX_RECENT);
    }

    pub(crate) fn append_recent(&mut self, gif: Gif) -> bool {
        if self.recent.len() >= MAX_RECENT
            || self.recent.iter().any(|existing| existing.url == gif.url)
        {
            return false;
        }
        self.recent.push(gif);
        true
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.favorites.is_empty() && self.tags.is_empty() && self.recent.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::new(Vec::new(), Vec::new(), Vec::new(), self.tile_size);
    }

    pub(crate) fn clear_recent(&mut self) {
        self.recent.clear();
    }

    pub(crate) fn set_tile_size(&mut self, size: u16) {
        self.tile_size = size.clamp(MIN_TILE_SIZE, MAX_TILE_SIZE);
    }

    fn reindex(&mut self) {
        self.index.clear();
        for (index, favorite) in self.favorites.iter().enumerate() {
            self.index.insert(favorite.gif.url.clone(), index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(library: &GifLibrary) -> Vec<Arc<str>> {
        library
            .filter(Collection::Favorites, "", None, false)
            .into_iter()
            .map(|gif| gif.url)
            .collect()
    }

    #[test]
    fn favorites_list_newest_first_and_ignore_duplicates() {
        let mut library = GifLibrary::default();
        library.set_favorite(&gif("a"), true);
        library.set_favorite(&gif("b"), true);
        library.set_favorite(&gif("a"), true);
        assert_eq!(urls(&library), [Arc::from("b"), Arc::from("a")]);
        library.set_favorite(&gif("b"), false);
        assert_eq!(urls(&library), [Arc::from("a")]);
    }

    #[test]
    fn recent_is_deduplicated_newest_first_and_capped() {
        let mut library = GifLibrary::default();
        for index in 0..MAX_RECENT + 5 {
            library.push_recent(gif(&index.to_string()));
        }
        library.push_recent(gif("50"));
        assert_eq!(library.recent.len(), MAX_RECENT);
        assert_eq!(&*library.recent[0].url, "50");
        assert_eq!(
            library
                .recent
                .iter()
                .filter(|gif| &*gif.url == "50")
                .count(),
            1
        );
    }

    #[test]
    fn clearing_removes_everything_but_the_tile_size() {
        let mut library = GifLibrary::default();
        library.set_tile_size(240);
        let tag = library.create_tag("cats").expect("tag name is not empty");
        library.set_tag(tag, &[gif("a")], true);
        library.push_recent(gif("b"));
        library.clear();
        assert!(library.is_empty());
        assert!(library.favorite("a").is_none());
        assert_eq!(library.tile_size, 240);
    }
}
