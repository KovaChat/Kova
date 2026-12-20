use std::sync::Arc;

use emojis::{Group, SkinTone};

use super::{Emoji, EmojiPack};

pub const SKIN_TONES: u8 = 6;
const TONES: [SkinTone; SKIN_TONES as usize] = [
    SkinTone::Default,
    SkinTone::Light,
    SkinTone::MediumLight,
    SkinTone::Medium,
    SkinTone::MediumDark,
    SkinTone::Dark,
];
const TONE_SAMPLE: &str = "\u{270b}";
const VARIATION_SELECTOR: char = '\u{fe0f}';
const NAME_RANK: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmojiCategory {
    Smileys,
    People,
    Nature,
    Food,
    Travel,
    Activities,
    Objects,
    Symbols,
    Flags,
}

impl EmojiCategory {
    pub const ALL: [Self; 9] = [
        Self::Smileys,
        Self::People,
        Self::Nature,
        Self::Food,
        Self::Travel,
        Self::Activities,
        Self::Objects,
        Self::Symbols,
        Self::Flags,
    ];

    pub fn emoji(self, tone: u8) -> Vec<Emoji> {
        self.group()
            .emojis()
            .map(|emoji| unicode_emoji(emoji, tone))
            .collect()
    }

    fn group(self) -> Group {
        match self {
            Self::Smileys => Group::SmileysAndEmotion,
            Self::People => Group::PeopleAndBody,
            Self::Nature => Group::AnimalsAndNature,
            Self::Food => Group::FoodAndDrink,
            Self::Travel => Group::TravelAndPlaces,
            Self::Activities => Group::Activities,
            Self::Objects => Group::Objects,
            Self::Symbols => Group::Symbols,
            Self::Flags => Group::Flags,
        }
    }
}

pub fn tone_sample(tone: u8) -> Emoji {
    unicode_emoji(
        emojis::get(TONE_SAMPLE).expect("raised hand is an emoji"),
        tone,
    )
}

pub fn unicode_shortcode(code: &str, tone: u8) -> Option<&'static str> {
    emojis::get_by_shortcode(code).map(|emoji| toned(emoji, tone).as_str())
}

pub(crate) fn is_emoji(text: &str) -> bool {
    emojis::get(text).is_some() || emojis::get(text.trim_end_matches(VARIATION_SELECTOR)).is_some()
}

pub(crate) fn base_shortcode(text: &str) -> Option<&'static str> {
    let emoji = emojis::get(text)?;
    emoji
        .skin_tones()
        .and_then(|mut tones| tones.next())
        .unwrap_or(emoji)
        .shortcode()
}

fn toned(emoji: &'static emojis::Emoji, tone: u8) -> &'static emojis::Emoji {
    TONES
        .get(usize::from(tone))
        .and_then(|tone| emoji.with_skin_tone(*tone))
        .unwrap_or(emoji)
}

fn unicode_emoji(emoji: &'static emojis::Emoji, tone: u8) -> Emoji {
    Emoji {
        key: toned(emoji, tone).as_str().into(),
        shortcode: emoji.shortcode().map(Arc::from),
        media: None,
    }
}

#[derive(Clone, Copy)]
enum Candidate<'a> {
    Unicode(&'static emojis::Emoji),
    Custom(&'a Emoji),
}

pub fn search(
    query: &str,
    packs: &[EmojiPack],
    favorites: &[Emoji],
    tone: u8,
    limit: usize,
) -> Vec<Emoji> {
    let query = query.trim().trim_matches(':').to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<((bool, u8, usize, usize), Candidate)> = Vec::new();
    for (order, emoji) in packs.iter().flat_map(|pack| &pack.emoji).enumerate() {
        let Some(shortcode) = &emoji.shortcode else {
            continue;
        };
        if let Some(rank) = rank(&shortcode.to_lowercase(), &query) {
            let favorite = favorites.contains(emoji);
            found.push((
                (!favorite, rank, shortcode.len(), order),
                Candidate::Custom(emoji),
            ));
        }
    }
    for (order, emoji) in emojis::iter().enumerate() {
        let best = emoji
            .shortcodes()
            .filter_map(|shortcode| rank(shortcode, &query).map(|rank| (rank, shortcode.len())))
            .min()
            .or_else(|| {
                emoji
                    .name()
                    .split(' ')
                    .any(|word| word.starts_with(&query))
                    .then_some((NAME_RANK, emoji.name().len()))
            });
        if let Some((rank, length)) = best {
            let toned_key = toned(emoji, tone).as_str();
            let favorite = favorites
                .iter()
                .any(|favorite| *favorite.key == *toned_key || *favorite.key == *emoji.as_str());
            found.push(((!favorite, rank, length, order), Candidate::Unicode(emoji)));
        }
    }
    found.sort_unstable_by_key(|(key, _)| *key);
    let mut results: Vec<Emoji> = Vec::with_capacity(limit);
    for (_, candidate) in found {
        if results.len() == limit {
            break;
        }
        let emoji = match candidate {
            Candidate::Unicode(emoji) => unicode_emoji(emoji, tone),
            Candidate::Custom(emoji) => emoji.clone(),
        };
        if !results.contains(&emoji) {
            results.push(emoji);
        }
    }
    results
}

fn rank(shortcode: &str, query: &str) -> Option<u8> {
    if shortcode == query {
        Some(0)
    } else if shortcode.starts_with(query) {
        Some(1)
    } else if shortcode
        .split(['_', '-'])
        .skip(1)
        .any(|word| word.starts_with(query))
    {
        Some(2)
    } else if shortcode.contains(query) {
        Some(3)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emoji::PackRef;

    fn pack(codes: &[&str]) -> EmojiPack {
        EmojiPack {
            id: "personal".into(),
            name: None,
            avatar: None,
            emoji: codes
                .iter()
                .map(|code| Emoji::from_key(&format!("mxc://localhost/{code}"), Some(code)))
                .collect(),
            pack: PackRef::Personal,
        }
    }

    fn keys(results: &[Emoji]) -> Vec<&str> {
        results.iter().map(|emoji| &*emoji.key).collect()
    }

    #[test]
    fn exact_and_prefix_matches_rank_before_substrings() {
        let results = search(":sob", &[], &[], 0, 5);
        assert_eq!(results[0].key.as_ref(), "\u{1f62d}");
        assert_eq!(results[0].shortcode.as_deref(), Some("sob"));
        let thumbs = search("+1", &[], &[], 0, 1);
        assert_eq!(keys(&thumbs), vec!["\u{1f44d}"]);
        assert!(
            search("thumbsup", &[], &[], 0, 3)[0]
                .key
                .starts_with('\u{1f44d}')
        );
    }

    #[test]
    fn favorites_rank_first_and_custom_emoji_are_found() {
        let packs = [pack(&["sobbing_cat", "blob"])];
        let results = search("sob", &packs, &[], 0, 3);
        assert_eq!(results[0].key.as_ref(), "\u{1f62d}");
        assert_eq!(results[1].key.as_ref(), "mxc://localhost/sobbing_cat");
        let favorite = packs[0].emoji[0].clone();
        let results = search("sob", &packs, &[favorite], 0, 3);
        assert_eq!(results[0].key.as_ref(), "mxc://localhost/sobbing_cat");
        assert!(search("zzzz", &packs, &[], 0, 3).is_empty());
        assert!(search("::", &packs, &[], 0, 3).is_empty());
    }

    #[test]
    fn skin_tones_apply_to_results_and_shortcodes() {
        let results = search("+1", &[], &[], 3, 1);
        assert_eq!(results[0].key.as_ref(), "\u{1f44d}\u{1f3fd}");
        assert_eq!(unicode_shortcode("+1", 0), Some("\u{1f44d}"));
        assert_eq!(unicode_shortcode("sob", 5), Some("\u{1f62d}"));
        assert_eq!(base_shortcode("\u{1f44d}\u{1f3fd}"), Some("+1"));
        assert_eq!(tone_sample(0).key.as_ref(), TONE_SAMPLE);
    }
}
