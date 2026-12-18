//! Foreground playback claim. Port of `player/datasource/PlaybackClaim.kt`:
//! speculative warming for the claimed video stands down so a background
//! prefetch never competes with the player for the same bytes.

#[derive(Default)]
pub struct PlaybackClaim {
    pub video_id: Option<String>,
}

impl PlaybackClaim {
    pub fn new(video_id: Option<String>) -> Self {
        Self { video_id }
    }

    /// True when foreground playback owns `candidate`, so warming must stop.
    pub fn blocks(&self, candidate: Option<&str>) -> bool {
        let Some(owned) = self.video_id.as_deref() else { return false };
        candidate.is_none() || candidate == Some(owned)
    }
}

/// Shared TTL for persisted player prefs (3650 days).
pub const PREF_TTL_MS: i64 = 3650 * 24 * 60 * 60 * 1000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_blocks_only_owned_or_anonymous() {
        let claim = PlaybackClaim::new(Some("abc".to_string()));
        assert!(claim.blocks(Some("abc")));
        assert!(claim.blocks(None));
        assert!(!claim.blocks(Some("other")));
        let unclaimed = PlaybackClaim::default();
        assert!(!unclaimed.blocks(Some("abc")));
        assert!(!unclaimed.blocks(None));
        assert_eq!(PREF_TTL_MS, 315_360_000_000);
    }
}
