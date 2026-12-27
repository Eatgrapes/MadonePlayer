use std::{cell::RefCell, num::NonZeroUsize};

use lru::LruCache;
use skia_safe::{Image, gpu::graphite, image::RequiredProperties};

const TEXTURE_BUDGET: usize = 64 * 1024 * 1024;
const MAX_IMAGES: NonZeroUsize = NonZeroUsize::new(256).unwrap();

type Key = (u32, bool);

#[derive(Default)]
pub(crate) struct ImageProvider(RefCell<Cache>);

struct Cache {
    images: LruCache<Key, (Image, usize)>,
    bytes: usize,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            images: LruCache::new(MAX_IMAGES),
            bytes: 0,
        }
    }
}

impl Cache {
    fn remember(&mut self, key: Key, texture: &Image, size: usize) {
        if size == 0 || size > TEXTURE_BUDGET {
            return;
        }
        if let Some((_, (_, old_size))) = self.images.push(key, (texture.clone(), size)) {
            self.bytes -= old_size;
        }
        self.bytes += size;
        while self.bytes > TEXTURE_BUDGET {
            let Some((_, (_, old_size))) = self.images.pop_lru() else {
                break;
            };
            self.bytes -= old_size;
        }
    }
}

impl graphite::ImageProvider for ImageProvider {
    fn find_or_create(
        &self,
        recorder: &graphite::BorrowedRecorder,
        image: &Image,
        required: RequiredProperties,
    ) -> Option<Image> {
        let key = (image.unique_id(), required.mipmapped);
        if let Some((texture, _)) = self.0.borrow_mut().images.get(&key) {
            return Some(texture.clone());
        }
        // A picture upload can recursively request other images from this provider.
        let texture = recorder.texture_from_image(image, required)?;
        self.0
            .borrow_mut()
            .remember(key, &texture, texture.texture_size());
        Some(texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_budget_evicts_cold_entries_and_accounts_for_replacements() {
        let mut cache = Cache::default();
        let image = skia_safe::surfaces::raster_n32_premul((1, 1))
            .unwrap()
            .image_snapshot();
        let half = TEXTURE_BUDGET / 2;
        cache.remember((1, false), &image, half);
        cache.remember((2, false), &image, half);
        cache.images.get(&(1, false)).unwrap();
        cache.remember((1, true), &image, half);
        assert!(!cache.images.contains(&(2, false)));
        assert!(cache.images.contains(&(1, false)));
        cache.remember((1, true), &image, 16);
        cache.remember((3, false), &image, TEXTURE_BUDGET + 1);
        assert_eq!(cache.bytes, half + 16);
        assert_eq!(cache.images.len(), 2);
    }
}
