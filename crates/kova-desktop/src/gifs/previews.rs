use kova_platform::clock::Instant;
use std::sync::Arc;

use rustc_hash::FxHashMap;

use super::player::Player;

const BUDGET_BYTES: usize = 64 * 1024 * 1024;
const CLOSED_BUDGET_BYTES: usize = 8 * 1024 * 1024;
const STALE_FRAMES: u64 = 2;

pub enum Preview {
    Loading,
    Ready(Player),
    Failed,
}

struct Entry {
    preview: Preview,
    used: u64,
}

impl Entry {
    fn bytes(&self) -> usize {
        match &self.preview {
            Preview::Ready(player) => player.bytes(),
            Preview::Loading | Preview::Failed => 0,
        }
    }
}

#[derive(Default)]
pub struct Previews {
    entries: FxHashMap<Arc<str>, Entry>,
    frame: u64,
}

impl Previews {
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    pub fn get(&mut self, src: &str) -> Option<&Preview> {
        let entry = self.entries.get_mut(src)?;
        entry.used = self.frame;
        Some(&entry.preview)
    }

    pub fn advance(&mut self, src: &str, now: Instant) -> Option<Instant> {
        match &mut self.entries.get_mut(src)?.preview {
            Preview::Ready(player) => player.advance(now),
            Preview::Loading | Preview::Failed => None,
        }
    }

    pub fn request(&mut self, src: &Arc<str>) -> bool {
        if let Some(entry) = self.entries.get_mut(src) {
            entry.used = self.frame;
            return false;
        }
        self.entries.insert(
            src.clone(),
            Entry {
                preview: Preview::Loading,
                used: self.frame,
            },
        );
        true
    }

    pub fn is_wanted(&self, src: &str) -> bool {
        self.entries.get(src).is_some_and(|entry| {
            matches!(entry.preview, Preview::Loading) && entry.used + STALE_FRAMES >= self.frame
        })
    }

    pub fn forget(&mut self, src: &str) {
        if self
            .entries
            .get(src)
            .is_some_and(|entry| matches!(entry.preview, Preview::Loading))
        {
            self.entries.remove(src);
        }
    }

    pub fn insert(&mut self, src: &str, player: Option<Player>) {
        let Some(entry) = self
            .entries
            .get_mut(src)
            .filter(|entry| matches!(entry.preview, Preview::Loading))
        else {
            return;
        };
        entry.preview = player.map_or(Preview::Failed, Preview::Ready);
        self.evict(BUDGET_BYTES);
    }

    pub fn shrink(&mut self) {
        self.entries
            .retain(|_, entry| matches!(entry.preview, Preview::Ready(_)));
        self.begin_frame();
        self.evict(CLOSED_BUDGET_BYTES);
    }

    fn evict(&mut self, budget: usize) {
        let mut bytes: usize = self.entries.values().map(Entry::bytes).sum();
        if bytes <= budget {
            return;
        }
        let mut candidates: Vec<(u64, Arc<str>)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.used < self.frame && entry.bytes() > 0)
            .map(|(src, entry)| (entry.used, src.clone()))
            .collect();
        candidates.sort_unstable_by_key(|(used, _)| *used);
        for (_, src) in candidates {
            if bytes <= budget {
                break;
            }
            if let Some(entry) = self.entries.remove(&src) {
                bytes = bytes.saturating_sub(entry.bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat};
    use std::io::Cursor;

    fn player(bytes: usize) -> Player {
        let mut picture = Cursor::new(Vec::new());
        DynamicImage::new_rgba8(1, 1)
            .write_to(&mut picture, ImageFormat::Png)
            .unwrap();
        let mut player = Player::start(picture.into_inner().into(), 1).unwrap();
        player.compressed_bytes = bytes;
        player
    }

    #[test]
    fn least_recently_used_previews_are_released_past_the_budget() {
        let mut previews = Previews::default();
        let half = BUDGET_BYTES / 2 + 1;
        for src in ["a", "b", "c"] {
            previews.begin_frame();
            let src: Arc<str> = src.into();
            assert!(previews.request(&src));
            assert!(previews.is_wanted(&src));
            previews.insert(&src, Some(player(half)));
            assert_eq!(previews.entries.len(), 1);
        }
        assert!(previews.get("a").is_none());
        assert!(previews.get("b").is_none());
        assert!(matches!(previews.get("c"), Some(Preview::Ready(_))));
        previews.begin_frame();
        previews.begin_frame();
        previews.begin_frame();
        let stale: Arc<str> = "d".into();
        previews.request(&stale);
        previews.frame += STALE_FRAMES + 1;
        assert!(!previews.is_wanted(&stale));
        previews.shrink();
        assert!(previews.entries.is_empty());
        let small: Arc<str> = "e".into();
        previews.request(&small);
        previews.insert(&small, Some(player(CLOSED_BUDGET_BYTES / 2)));
        previews.shrink();
        assert!(previews.get("e").is_some());
    }
}
