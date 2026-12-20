use super::{GifLibrary, gif::Gif};

impl GifLibrary {
    pub fn tags_of(&self, url: &str) -> &[u16] {
        self.favorite(url)
            .map_or(&[], |favorite| favorite.tags.as_slice())
    }

    pub fn find_tag(&self, name: &str) -> Option<u16> {
        let name = name.trim().to_lowercase();
        self.tags
            .iter()
            .position(|tag| tag.to_lowercase() == name)
            .map(|index| index as u16)
    }

    pub fn tag_counts(&self) -> (Vec<u32>, u32) {
        let mut counts = vec![0; self.tags.len()];
        let mut untagged = 0;
        for favorite in &self.favorites {
            if favorite.tags.is_empty() {
                untagged += 1;
            }
            for tag in &favorite.tags {
                counts[usize::from(*tag)] += 1;
            }
        }
        (counts, untagged)
    }

    pub(crate) fn create_tag(&mut self, name: &str) -> Option<u16> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        if let Some(existing) = self.find_tag(name) {
            return Some(existing);
        }
        self.tags.push(name.into());
        Some((self.tags.len() - 1) as u16)
    }

    pub(crate) fn rename_tag(&mut self, tag: u16, name: &str) {
        let name = name.trim();
        if name.is_empty() || usize::from(tag) >= self.tags.len() {
            return;
        }
        match self.find_tag(name) {
            Some(existing) if existing != tag => {
                for favorite in &mut self.favorites {
                    if favorite.tags.contains(&tag) && !favorite.tags.contains(&existing) {
                        favorite.tags.push(existing);
                    }
                }
                self.delete_tag(tag);
            }
            _ => self.tags[usize::from(tag)] = name.into(),
        }
    }

    pub fn is_hidden(&self, tag: u16) -> bool {
        self.hidden.contains(&tag)
    }

    pub(crate) fn set_hidden(&mut self, tag: u16, hidden: bool) {
        if usize::from(tag) >= self.tags.len() {
            return;
        }
        match (
            self.hidden.iter().position(|existing| *existing == tag),
            hidden,
        ) {
            (None, true) => self.hidden.push(tag),
            (Some(position), false) => {
                self.hidden.remove(position);
            }
            _ => {}
        }
    }

    pub(crate) fn delete_tag(&mut self, tag: u16) {
        if usize::from(tag) >= self.tags.len() {
            return;
        }
        self.tags.remove(usize::from(tag));
        self.hidden.retain(|existing| *existing != tag);
        for existing in &mut self.hidden {
            if *existing > tag {
                *existing -= 1;
            }
        }
        for favorite in &mut self.favorites {
            favorite.tags.retain(|existing| *existing != tag);
            for existing in &mut favorite.tags {
                if *existing > tag {
                    *existing -= 1;
                }
            }
        }
    }

    pub(crate) fn set_tag(&mut self, tag: u16, gifs: &[Gif], enabled: bool) {
        if usize::from(tag) >= self.tags.len() {
            return;
        }
        for gif in gifs {
            if enabled {
                self.insert_favorite(gif.clone(), None);
            }
            let Some(index) = self.index.get(&gif.url).copied() else {
                continue;
            };
            let tags = &mut self.favorites[index].tags;
            match (tags.iter().position(|existing| *existing == tag), enabled) {
                (None, true) => tags.push(tag),
                (Some(position), false) => {
                    tags.remove(position);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::filter::Collection;
    use super::super::gif::gif;
    use super::*;

    #[test]
    fn hidden_tags_hide_their_gifs_until_the_tag_is_selected() {
        let mut library = GifLibrary::default();
        let nsfw = library.create_tag("nsfw").expect("tag");
        let cats = library.create_tag("cats").expect("tag");
        library.set_tag(nsfw, &[gif("spicy")], true);
        library.set_tag(cats, &[gif("cat"), gif("spicy")], true);
        library.set_favorite(&gif("plain"), true);
        library.set_hidden(nsfw, true);
        let shown = |tag: Option<u16>| -> Vec<Arc<str>> {
            library
                .filter(Collection::Favorites, "", tag, false)
                .into_iter()
                .map(|gif| gif.url)
                .collect()
        };
        assert_eq!(shown(None), [Arc::from("plain"), Arc::from("cat")]);
        assert_eq!(shown(Some(cats)), [Arc::from("cat")]);
        assert_eq!(shown(Some(nsfw)), [Arc::from("spicy")]);
        library.delete_tag(nsfw);
        assert!(library.hidden.is_empty());
    }

    #[test]
    fn hidden_tags_survive_packing_and_follow_deleted_tags() {
        let mut library = GifLibrary::default();
        let first = library.create_tag("first").expect("tag");
        let second = library.create_tag("second").expect("tag");
        library.set_hidden(second, true);
        library.delete_tag(first);
        assert!(library.is_hidden(0));
        let packed = crate::gifs::chunks::pack(&library, None);
        let chunks: Vec<Option<_>> = packed.chunks.into_iter().map(Some).collect();
        let restored = crate::gifs::chunks::unpack(&packed.meta, &chunks, Some(&packed.recent));
        assert!(restored.is_hidden(0));
    }

    #[test]
    fn creating_a_tag_trims_and_reuses_existing_names_case_insensitively() {
        let mut library = GifLibrary::default();
        assert_eq!(library.create_tag("  Cats "), Some(0));
        assert_eq!(library.create_tag("CATS"), Some(0));
        assert_eq!(library.create_tag("   "), None);
        assert_eq!(library.tags, [Arc::from("Cats")]);
    }

    #[test]
    fn tagging_a_gif_favorites_it_and_untagging_keeps_it() {
        let mut library = GifLibrary::default();
        let tag = library.create_tag("cats").expect("tag name is not empty");
        library.set_tag(tag, &[gif("a"), gif("b")], true);
        assert_eq!(library.tags_of("a"), [0]);
        assert_eq!(library.tags_of("b"), [0]);
        library.set_tag(tag, &[gif("a")], false);
        assert!(library.tags_of("a").is_empty());
        assert!(library.favorite("a").is_some());
    }

    #[test]
    fn renaming_into_an_existing_tag_merges_them() {
        let mut library = GifLibrary::default();
        let cats = library.create_tag("cats").expect("tag name is not empty");
        let kittens = library
            .create_tag("kittens")
            .expect("tag name is not empty");
        let dogs = library.create_tag("dogs").expect("tag name is not empty");
        library.set_tag(cats, &[gif("a"), gif("b")], true);
        library.set_tag(kittens, &[gif("b"), gif("c")], true);
        library.set_tag(dogs, &[gif("c")], true);
        library.rename_tag(kittens, "Cats");
        assert_eq!(library.tags, [Arc::from("cats"), Arc::from("dogs")]);
        assert_eq!(library.tags_of("a"), [0]);
        assert_eq!(library.tags_of("b"), [0]);
        assert_eq!(library.tags_of("c"), [1, 0]);
        library.rename_tag(0, "Felines");
        assert_eq!(&*library.tags[0], "Felines");
    }

    #[test]
    fn deleting_a_tag_removes_it_everywhere_and_shifts_later_tags() {
        let mut library = GifLibrary::default();
        let cats = library.create_tag("cats").expect("tag name is not empty");
        let dogs = library.create_tag("dogs").expect("tag name is not empty");
        library.set_tag(cats, &[gif("a")], true);
        library.set_tag(dogs, &[gif("a"), gif("b")], true);
        library.delete_tag(cats);
        assert_eq!(library.tags, [Arc::from("dogs")]);
        assert_eq!(library.tags_of("a"), [0]);
        assert_eq!(library.tags_of("b"), [0]);
    }
}
