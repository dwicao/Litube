//! Retains refused clients briefly; a network error never defers a client.
//! Port of `extractor/AdaptiveClientOrder.kt` (clock supplied by the caller).

use std::collections::HashSet;
use std::sync::Mutex;

const REFUSAL_TTL_MS: i64 = 30_000;
const MAX_REFUSALS: usize = 64;

#[derive(Default)]
pub struct AdaptiveClientOrder {
    // (video_id, identity, client) -> expiry, in insertion order.
    refused: Mutex<Vec<((String, String, String), i64)>>,
}

impl AdaptiveClientOrder {
    pub fn new() -> Self {
        Self::default()
    }

    /// A refused media response defers this client for this video only; it
    /// remains a last resort.
    pub fn media_forbidden(&self, video_id: &str, identity: &str, client: &str, now_ms: i64) {
        let Ok(mut refused) = self.refused.lock() else { return };
        refused.retain(|(_, expiry)| *expiry > now_ms);
        let key = (video_id.to_string(), identity.to_string(), client.to_string());
        if let Some(entry) = refused.iter_mut().find(|(existing, _)| existing == &key) {
            entry.1 = now_ms + REFUSAL_TTL_MS;
        } else {
            refused.push((key, now_ms + REFUSAL_TTL_MS));
        }
        while refused.len() > MAX_REFUSALS {
            refused.remove(0);
        }
    }

    pub fn refused_for(&self, video_id: &str, identity: &str, now_ms: i64) -> Vec<String> {
        let Ok(mut refused) = self.refused.lock() else { return Vec::new() };
        refused.retain(|(_, expiry)| *expiry > now_ms);
        let mut seen = HashSet::new();
        refused
            .iter()
            .filter(|((video, who, _), _)| video == video_id && who == identity)
            .map(|((_, _, client), _)| client.clone())
            .filter(|client| seen.insert(client.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_scoped_to_video_and_identity() {
        let order = AdaptiveClientOrder::new();
        order.media_forbidden("v1", "id-a", "WEB", 1_000);
        assert_eq!(order.refused_for("v1", "id-a", 2_000), vec!["WEB".to_string()]);
        assert!(order.refused_for("v1", "id-b", 2_000).is_empty());
        assert!(order.refused_for("v2", "id-a", 2_000).is_empty());
    }

    #[test]
    fn refusals_expire() {
        let order = AdaptiveClientOrder::new();
        order.media_forbidden("v1", "id-a", "IOS", 0);
        assert_eq!(order.refused_for("v1", "id-a", 29_999).len(), 1);
        assert!(order.refused_for("v1", "id-a", 30_000).is_empty());
    }

    #[test]
    fn re_refusal_refreshes_and_caps() {
        let order = AdaptiveClientOrder::new();
        order.media_forbidden("v", "i", "WEB", 0);
        order.media_forbidden("v", "i", "WEB", 20_000);
        assert_eq!(order.refused_for("v", "i", 49_999).len(), 1);
        for n in 0..100 {
            order.media_forbidden(&format!("video-{n}"), "i", "WEB", 20_000);
        }
        // Oldest entries were evicted past the cap.
        assert!(order.refused_for("video-0", "i", 20_000).is_empty());
        assert_eq!(order.refused_for("video-99", "i", 20_000).len(), 1);
    }
}
