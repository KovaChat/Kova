use std::sync::Arc;

use gpui::RenderImage;
use image::{DynamicImage, Frame, imageops::FilterType};
use rustc_hash::FxHashMap;

const CAPACITY: usize = 256;
const BYTES_PER_PIXEL: usize = 4;
const SMALL_THUMBNAIL: u32 = 32;
const LARGE_THUMBNAIL: u32 = 96;

pub enum State {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

struct Entry {
    state: State,
    used: u64,
}

#[derive(Default)]
pub struct Cache {
    entries: FxHashMap<(Arc<str>, u32), Entry>,
    tick: u64,
}

impl Cache {
    pub fn touch(&mut self, key: &Arc<str>, size: u32) -> Option<&State> {
        self.tick += 1;
        let entry = self.entries.get_mut(&(key.clone(), size))?;
        entry.used = self.tick;
        Some(&entry.state)
    }

    pub fn is_loading(&self, key: &Arc<str>, size: u32) -> bool {
        self.entries
            .get(&(key.clone(), size))
            .is_some_and(|entry| matches!(entry.state, State::Loading))
    }

    pub fn start(&mut self, key: Arc<str>, size: u32) {
        self.tick += 1;
        self.entries.insert(
            (key, size),
            Entry {
                state: State::Loading,
                used: self.tick,
            },
        );
    }

    pub fn finish(
        &mut self,
        key: Arc<str>,
        size: u32,
        image: Option<Arc<RenderImage>>,
    ) -> Vec<Arc<RenderImage>> {
        let Some(entry) = self.entries.get_mut(&(key, size)) else {
            return Vec::new();
        };
        entry.state = image.map_or(State::Failed, State::Ready);
        self.evict()
    }

    pub fn forget_failed(&mut self) {
        self.entries
            .retain(|_, entry| !matches!(entry.state, State::Failed));
    }

    fn evict(&mut self) -> Vec<Arc<RenderImage>> {
        let excess = self.entries.len().saturating_sub(CAPACITY);
        if excess == 0 {
            return Vec::new();
        }
        let mut settled: Vec<(u64, (Arc<str>, u32))> = self
            .entries
            .iter()
            .filter(|(_, entry)| !matches!(entry.state, State::Loading))
            .map(|(key, entry)| (entry.used, key.clone()))
            .collect();
        settled.sort_unstable_by_key(|(used, _)| *used);
        settled
            .into_iter()
            .take(excess)
            .filter_map(|(_, key)| match self.entries.remove(&key)?.state {
                State::Ready(image) => Some(image),
                State::Loading | State::Failed => None,
            })
            .collect()
    }
}

pub fn thumbnail_size(display_size: f32, scale_factor: f32) -> u32 {
    if display_size * scale_factor <= SMALL_THUMBNAIL as f32 {
        SMALL_THUMBNAIL
    } else {
        LARGE_THUMBNAIL
    }
}

pub fn decode(bytes: &[u8], size: u32) -> Option<Arc<RenderImage>> {
    let image = image::load_from_memory(bytes).ok()?;
    Some(fill(image, size, size))
}

pub fn fill(image: DynamicImage, width: u32, height: u32) -> Arc<RenderImage> {
    let mut image = if image.width() > width || image.height() > height {
        image.resize_to_fill(width, height, FilterType::Triangle)
    } else {
        image
    }
    .into_rgba8();
    for pixel in image.as_chunks_mut::<BYTES_PER_PIXEL>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new([Frame::new(image)]))
}

#[cfg(test)]
mod tests {
    use image::RgbaImage;

    use super::*;

    fn image() -> Arc<RenderImage> {
        Arc::new(RenderImage::new([Frame::new(RgbaImage::new(1, 1))]))
    }

    #[test]
    fn least_recently_used_avatars_are_released_past_the_capacity() {
        let mut cache = Cache::default();
        let keys: Vec<Arc<str>> = (0..=CAPACITY)
            .map(|index| index.to_string().into())
            .collect();
        for key in &keys[..CAPACITY] {
            cache.start(key.clone(), LARGE_THUMBNAIL);
            assert!(
                cache
                    .finish(key.clone(), LARGE_THUMBNAIL, Some(image()))
                    .is_empty()
            );
        }
        cache.touch(&keys[0], LARGE_THUMBNAIL);
        cache.start(keys[CAPACITY].clone(), LARGE_THUMBNAIL);
        let released = cache.finish(keys[CAPACITY].clone(), LARGE_THUMBNAIL, Some(image()));
        assert_eq!(released.len(), 1);
        assert!(cache.touch(&keys[0], LARGE_THUMBNAIL).is_some());
        assert!(cache.touch(&keys[1], LARGE_THUMBNAIL).is_none());
        assert_eq!(cache.entries.len(), CAPACITY);
    }

    #[test]
    fn loading_avatars_are_never_evicted() {
        let mut cache = Cache::default();
        let pending: Arc<str> = "pending".into();
        cache.start(pending.clone(), SMALL_THUMBNAIL);
        for index in 0..=CAPACITY {
            let key: Arc<str> = index.to_string().into();
            cache.start(key.clone(), SMALL_THUMBNAIL);
            cache.finish(key, SMALL_THUMBNAIL, None);
        }
        assert!(matches!(
            cache.touch(&pending, SMALL_THUMBNAIL),
            Some(State::Loading)
        ));
        assert!(cache.is_loading(&pending, SMALL_THUMBNAIL));
        assert!(!cache.is_loading(&pending, LARGE_THUMBNAIL));
    }

    #[test]
    fn small_avatars_on_low_density_screens_use_the_small_thumbnail() {
        assert_eq!(thumbnail_size(24.0, 1.0), SMALL_THUMBNAIL);
        assert_eq!(thumbnail_size(24.0, 2.0), LARGE_THUMBNAIL);
        assert_eq!(thumbnail_size(40.0, 1.0), LARGE_THUMBNAIL);
    }
}
