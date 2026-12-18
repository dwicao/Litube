//! Two bounded snapshots; re-normalize only when cookies change, without
//! delaying account fences.
//! Port of `extractor/MediaCookieIdentity.kt` (normalizer injected).

use std::sync::Mutex;

pub struct MediaCookieIdentity {
    state: Mutex<CookieState>,
}

#[derive(Default)]
struct CookieState {
    frozen: Option<String>,
    frozen_identity: String,
    live: Option<String>,
    live_identity: String,
}

impl MediaCookieIdentity {
    pub fn new() -> Self {
        Self { state: Mutex::new(CookieState::default()) }
    }

    pub fn matches(&self, snapshot: &str, current: &str, normalize: impl Fn(&str) -> String) -> bool {
        if snapshot == current {
            return true;
        }
        let Ok(mut state) = self.state.lock() else { return snapshot == current };
        if state.frozen.as_deref() != Some(snapshot) {
            state.frozen_identity = normalize(snapshot);
            state.frozen = Some(snapshot.to_string());
        }
        if state.live.as_deref() != Some(current) {
            state.live_identity = normalize(current);
            state.live = Some(current.to_string());
        }
        state.frozen_identity == state.live_identity
    }
}

impl Default for MediaCookieIdentity {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(cookies: &str) -> String {
        // Order-insensitive stand-in for auth-cookie normalization.
        let mut parts: Vec<&str> = cookies.split(';').map(str::trim).filter(|p| !p.is_empty()).collect();
        parts.sort();
        parts.join(";")
    }

    #[test]
    fn identical_snapshots_match_without_normalizing() {
        let identity = MediaCookieIdentity::new();
        assert!(identity.matches("a=1", "a=1", normalize));
    }

    #[test]
    fn reordered_cookies_match_after_normalization() {
        let identity = MediaCookieIdentity::new();
        assert!(identity.matches("b=2; a=1", "a=1; b=2", normalize));
        assert!(!identity.matches("a=1", "a=2", normalize));
        // Cached snapshots are reused for repeat checks.
        assert!(identity.matches("b=2; a=1", "a=1; b=2", normalize));
    }
}
