use super::{GifLibrary, gif::Gif};

const IGNORED_SEARCH_CHARACTERS: [char; 3] = ['-', '_', ' '];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Favorites,
    Recent,
}

fn normalize(text: &str) -> String {
    text.chars()
        .filter(|character| !IGNORED_SEARCH_CHARACTERS.contains(character))
        .flat_map(char::to_lowercase)
        .collect()
}

impl GifLibrary {
    pub fn filter(
        &self,
        collection: Collection,
        query: &str,
        tag: Option<u16>,
        untagged: bool,
    ) -> Vec<Gif> {
        let query = normalize(query);
        let tag_names: Vec<String> = if query.is_empty() {
            Vec::new()
        } else {
            self.tags.iter().map(|tag| normalize(tag)).collect()
        };
        let candidates: Box<dyn Iterator<Item = &Gif>> = match collection {
            Collection::Favorites => {
                Box::new(self.favorites.iter().rev().map(|favorite| &favorite.gif))
            }
            Collection::Recent => Box::new(self.recent.iter()),
        };
        candidates
            .filter(|gif| {
                let gif_tags = self.tags_of(&gif.url);
                if untagged && !gif_tags.is_empty() {
                    return false;
                }
                if gif_tags
                    .iter()
                    .any(|other| self.hidden.contains(other) && Some(*other) != tag)
                {
                    return false;
                }
                if tag.is_some_and(|tag| !gif_tags.contains(&tag)) {
                    return false;
                }
                query.is_empty()
                    || normalize(&gif.url).contains(&query)
                    || gif_tags
                        .iter()
                        .any(|tag| tag_names[usize::from(*tag)].contains(&query))
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::gif::gif;
    use super::*;

    #[test]
    fn filter_matches_links_and_tags_and_shows_only_the_selected_tag() {
        let mut library = GifLibrary::default();
        let cats = library
            .create_tag("Funny-Cats")
            .expect("tag name is not empty");
        let loud = library.create_tag("loud").expect("tag name is not empty");
        library.set_tag(
            cats,
            &[gif("https://x/one.gif"), gif("https://x/two.gif")],
            true,
        );
        library.set_tag(loud, &[gif("https://x/two.gif")], true);
        library.set_favorite(&gif("https://x/three.gif"), true);
        let found = |query: &str, tag: Option<u16>, untagged: bool| {
            library
                .filter(Collection::Favorites, query, tag, untagged)
                .into_iter()
                .map(|gif| gif.url)
                .collect::<Vec<_>>()
        };
        assert_eq!(found("funny cats", None, false).len(), 2);
        assert_eq!(
            found("THREE", None, false),
            [Arc::from("https://x/three.gif")]
        );
        assert_eq!(
            found("", Some(loud), false),
            [Arc::from("https://x/two.gif")]
        );
        assert_eq!(found("", None, true), [Arc::from("https://x/three.gif")]);
        assert_eq!(library.tag_counts(), (vec![2, 1], 1));
    }
}
