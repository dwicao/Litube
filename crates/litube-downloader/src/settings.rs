//! Downloader limits and preference defaults.
//! Port of `downloader/core/DownloadSettings.kt` (the prefs storage itself
//! stays in the shell).

pub const MAX_CONCURRENT_ITEMS: i32 = 2;
pub const MIN_CONNECTIONS: i64 = 1;
pub const MAX_CONNECTIONS: i64 = 16;
pub const DEFAULT_CONNECTIONS: i64 = 4;
pub const CHUNK_BYTES: i64 = 4 * 1024 * 1024;
pub const MAX_CONCURRENT_MUX: i32 = 1;
pub const MAX_RETRIES: i32 = 3;
pub const WIFI_ONLY_DEFAULT: bool = false;
pub const BACKOFF_MS: [i64; 3] = [1_000, 3_000, 10_000];
pub const DEFAULT_QUALITY: &str = "1080p";

/// Defaults when the shell has no stored download prefs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DownloadPrefsDefaults {
    pub wifi_only: bool,
    pub max_connections: i64,
    pub default_quality: &'static str,
}

impl Default for DownloadPrefsDefaults {
    fn default() -> Self {
        Self {
            wifi_only: WIFI_ONLY_DEFAULT,
            max_connections: DEFAULT_CONNECTIONS,
            default_quality: DEFAULT_QUALITY,
        }
    }
}

pub fn connections_in_range(value: i64) -> bool {
    (MIN_CONNECTIONS..=MAX_CONNECTIONS).contains(&value)
}

/// Retry delay for attempt index (0-based); past the table the last delay
/// repeats, mirroring a bounded backoff list lookup by the engine.
pub fn backoff_for_attempt(attempt: usize) -> i64 {
    BACKOFF_MS[attempt.min(BACKOFF_MS.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_kotlin() {
        let defaults = DownloadPrefsDefaults::default();
        assert!(!defaults.wifi_only);
        assert_eq!(defaults.max_connections, 4);
        assert_eq!(defaults.default_quality, "1080p");
        assert_eq!(MAX_CONCURRENT_ITEMS, 2);
        assert_eq!(MAX_CONCURRENT_MUX, 1);
        assert_eq!(MAX_RETRIES, 3);
        assert_eq!(CHUNK_BYTES, 4 * 1024 * 1024);
    }

    #[test]
    fn ranges_and_backoff() {
        assert!(connections_in_range(1));
        assert!(connections_in_range(16));
        assert!(!connections_in_range(0));
        assert!(!connections_in_range(17));
        assert_eq!(backoff_for_attempt(0), 1_000);
        assert_eq!(backoff_for_attempt(2), 10_000);
        assert_eq!(backoff_for_attempt(99), 10_000);
    }
}
