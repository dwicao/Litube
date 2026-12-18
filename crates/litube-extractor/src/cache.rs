//! Two-layer TTL cache (memory in front of a backing key/value store).
//! Rust counterpart of the Kotlin extractor `LayeredCache`/`MemCache` pair:
//! memory hits never touch the backing store, and backing hits are promoted
//! with a fresh TTL.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Backing store port; the Android shell implements it over its JSON cache.
pub trait KeyValueStore: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn put(&self, key: &str, value: &str);
}

#[derive(Default)]
pub struct MemoryStore {
    entries: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KeyValueStore for MemoryStore {
    fn get(&self, key: &str) -> Option<String> {
        self.entries.lock().ok().and_then(|map| map.get(key).cloned())
    }

    fn put(&self, key: &str, value: &str) {
        if let Ok(mut map) = self.entries.lock() {
            map.insert(key.to_string(), value.to_string());
        }
    }
}

pub struct LayeredCache {
    memory: Mutex<HashMap<String, (String, i64)>>,
    backing: Option<Arc<dyn KeyValueStore>>,
    ttl_ms: i64,
}

impl LayeredCache {
    pub fn new(backing: Option<Arc<dyn KeyValueStore>>, ttl_ms: i64) -> Self {
        Self { memory: Mutex::new(HashMap::new()), backing, ttl_ms }
    }

    pub fn get(&self, key: &str, now_ms: i64) -> Option<String> {
        if let Ok(mut map) = self.memory.lock() {
            if let Some((value, expires_at)) = map.get(key).cloned() {
                if expires_at > now_ms {
                    return Some(value);
                }
                map.remove(key);
            }
        }
        let value = self.backing.as_ref()?.get(key)?;
        self.put_memory(key, &value, now_ms);
        Some(value)
    }

    pub fn put(&self, key: &str, value: &str, now_ms: i64) {
        self.put_memory(key, value, now_ms);
        if let Some(backing) = &self.backing {
            backing.put(key, value);
        }
    }

    fn put_memory(&self, key: &str, value: &str, now_ms: i64) {
        if let Ok(mut map) = self.memory.lock() {
            map.insert(key.to_string(), (value.to_string(), now_ms.wrapping_add(self.ttl_ms)));
        }
    }

    pub fn invalidate(&self, key: &str) {
        if let Ok(mut map) = self.memory.lock() {
            map.remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_hit_then_expiry() {
        let cache = LayeredCache::new(None, 1_000);
        assert_eq!(cache.get("k", 0), None);
        cache.put("k", "v", 100);
        assert_eq!(cache.get("k", 500).unwrap(), "v");
        assert_eq!(cache.get("k", 1_100), None);
    }

    #[test]
    fn backing_promotion_and_invalidate() {
        let backing = Arc::new(MemoryStore::new());
        backing.put("seeded", "from-disk");
        let cache = LayeredCache::new(Some(backing), 5_000);
        assert_eq!(cache.get("seeded", 0).unwrap(), "from-disk");
        cache.put("fresh", "written", 0);
        cache.invalidate("fresh");
        // Backing still holds the written value, so it is promoted again.
        assert_eq!(cache.get("fresh", 10).unwrap(), "written");
        assert_eq!(cache.get("missing", 10), None);
    }

    #[test]
    fn memory_store_roundtrip() {
        let store = MemoryStore::new();
        store.put("a", "1");
        store.put("a", "2");
        assert_eq!(store.get("a").unwrap(), "2");
        assert_eq!(store.get("b"), None);
    }
}
