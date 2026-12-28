use std::collections::{HashMap, HashSet, VecDeque};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};

/// Default maximum number of decoded cover-art textures retained in RAM.
pub const DEFAULT_ART_CACHE_CAPACITY: usize = 48;

/// Bounded LRU texture cache for album cover artwork.
pub struct ArtCache {
    capacity: usize,
    entries: HashMap<String, TextureHandle>,
    order: VecDeque<String>,
    pending: HashSet<String>,
}

impl Default for ArtCache {
    fn default() -> Self {
        Self::new(DEFAULT_ART_CACHE_CAPACITY)
    }
}

impl ArtCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: HashMap::new(),
            order: VecDeque::new(),
            pending: HashSet::new(),
        }
    }

    /// Retrieves a cached texture handle and promotes its key to most-recently-used.
    pub fn get(&mut self, key: &str) -> Option<&TextureHandle> {
        if !self.entries.contains_key(key) {
            return None;
        }
        self.promote(key);
        self.entries.get(key)
    }

    /// Marks `key` as in-flight; returns `true` only if not cached and not already pending.
    pub fn mark_pending(&mut self, key: &str) -> bool {
        if self.entries.contains_key(key) || self.pending.contains(key) {
            return false;
        }
        self.pending.insert(key.to_string())
    }

    /// Removes `key` from the in-flight set (e.g. on fetch failure).
    pub fn clear_pending(&mut self, key: &str) {
        self.pending.remove(key);
    }

    /// Inserts decoded RGBA pixels as an `egui` texture, evicting oldest entries past capacity.
    pub fn insert_rgba(
        &mut self,
        ctx: &Context,
        key: String,
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    ) {
        self.pending.remove(&key);
        if width == 0 || height == 0 || rgba.len() != width * height * 4 {
            return;
        }

        let image = ColorImage::from_rgba_unmultiplied([width, height], &rgba);
        let handle = ctx.load_texture(format!("art:{key}"), image, TextureOptions::LINEAR);
        self.entries.insert(key.clone(), handle);
        self.promote(&key);

        while self.entries.len() > self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    fn promote(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }
}

/// Decodes arbitrary image bytes (PNG/JPEG/WebP) and thumbnails to at most `max_dim`.
pub fn decode_image_to_rgba(bytes: &[u8], max_dim: u32) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("Invalid image data: {e}"))?;
    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.thumbnail(max_dim, max_dim)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((w as usize, h as usize, rgba.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_rgba() -> Vec<u8> {
        vec![0, 255, 65, 255]
    }

    #[test]
    fn lru_evicts_least_recently_used_entry() {
        let ctx = Context::default();
        let mut cache = ArtCache::new(2);

        cache.insert_rgba(&ctx, "a".into(), 1, 1, tiny_rgba());
        cache.insert_rgba(&ctx, "b".into(), 1, 1, tiny_rgba());
        assert_eq!(cache.len(), 2);

        // Promote "a" so "b" becomes LRU.
        assert!(cache.get("a").is_some());
        cache.insert_rgba(&ctx, "c".into(), 1, 1, tiny_rgba());

        assert_eq!(cache.len(), 2);
        assert!(cache.contains("a"));
        assert!(!cache.contains("b"));
        assert!(cache.contains("c"));
    }

    #[test]
    fn pending_deduplicates_requests() {
        let mut cache = ArtCache::new(4);
        assert!(cache.mark_pending("cover1"));
        assert!(!cache.mark_pending("cover1"));
        cache.clear_pending("cover1");
        assert!(cache.mark_pending("cover1"));
    }

    #[test]
    fn decodes_embedded_png_asset_to_rgba() {
        let bytes = include_bytes!("../assets/ampbear-icon.png");
        let (w, h, rgba) = decode_image_to_rgba(bytes, 128).expect("decode png");
        assert!(w <= 128 && h <= 128);
        assert_eq!(rgba.len(), w * h * 4);
    }
}
