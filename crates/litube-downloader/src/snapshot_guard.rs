//! Web/native snapshot limits. Exceeding either bound is an explicit error;
//! the payload is never silently truncated.
//! Port of `downloader/core/DownloadSnapshotGuard.kt`.

use crate::model::{DownloadConfig, MAX_SNAPSHOT_BYTES, MAX_SNAPSHOT_ITEMS};

/// The per-item fields the byte estimate reads.
pub struct SnapshotItemView<'a> {
    pub video_id: &'a str,
    pub title: &'a str,
    pub author: Option<&'a str>,
    pub thumbnail_url: Option<&'a str>,
    pub config: &'a DownloadConfig,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SnapshotReject {
    TooManyItems { count: usize },
    TooLarge { bytes: i64 },
}

impl SnapshotReject {
    pub fn message(&self) -> String {
        match self {
            SnapshotReject::TooManyItems { .. } => format!(
                "batch snapshot exceeds {MAX_SNAPSHOT_ITEMS} items; refusing without truncation"
            ),
            SnapshotReject::TooLarge { .. } => format!(
                "batch snapshot exceeds {MAX_SNAPSHOT_BYTES} bytes; refusing without truncation"
            ),
        }
    }
}

pub fn estimated_bytes(
    name: &str,
    source_name: &str,
    config: &DownloadConfig,
    items: &[SnapshotItemView],
) -> i64 {
    // Kotlin counts UTF-16 code units; char count is the close Rust analog
    // for the guard estimate (the estimate only needs to be conservative).
    let mut n: i64 = 64 + (name.chars().count() as i64) * 2 + source_name.chars().count() as i64;
    for item in items {
        n += 160;
        let chars: i64 = item.video_id.chars().count() as i64
            + item.title.chars().count() as i64
            + item.author.map_or(0, |s| s.chars().count() as i64)
            + item.thumbnail_url.map_or(0, |s| s.chars().count() as i64)
            + item.config.fingerprint(item.video_id).chars().count() as i64;
        n += 2 * chars;
    }
    n += 2 * config.fingerprint("").chars().count() as i64;
    n
}

pub fn validate(
    name: &str,
    source_name: &str,
    config: &DownloadConfig,
    items: &[SnapshotItemView],
    payload_bytes: Option<i64>,
) -> Option<SnapshotReject> {
    if items.len() > MAX_SNAPSHOT_ITEMS {
        return Some(SnapshotReject::TooManyItems { count: items.len() });
    }
    let bytes = payload_bytes.unwrap_or_else(|| estimated_bytes(name, source_name, config, items));
    if bytes > MAX_SNAPSHOT_BYTES {
        return Some(SnapshotReject::TooLarge { bytes });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item<'a>(config: &'a DownloadConfig) -> SnapshotItemView<'a> {
        SnapshotItemView {
            video_id: "dQw4w9WgXcQ",
            title: "A title",
            author: Some("Author"),
            thumbnail_url: None,
            config,
        }
    }

    #[test]
    fn accepts_small_snapshot() {
        let config = DownloadConfig::default();
        let items = [item(&config)];
        assert!(validate("batch", "SHARE", &config, &items, None).is_none());
        assert!(validate("batch", "SHARE", &config, &items, Some(10)).is_none());
    }

    #[test]
    fn rejects_too_many_items_first() {
        let config = DownloadConfig::default();
        let many: Vec<SnapshotItemView> = (0..501).map(|_| item(&config)).collect();
        let reject = validate("b", "SHARE", &config, &many, Some(1)).unwrap();
        assert_eq!(reject, SnapshotReject::TooManyItems { count: 501 });
        assert!(reject.message().contains("without truncation"));
    }

    #[test]
    fn rejects_oversized_payload() {
        let config = DownloadConfig::default();
        let items = [item(&config)];
        let big = MAX_SNAPSHOT_BYTES + 1;
        let reject = validate("b", "SHARE", &config, &items, Some(big)).unwrap();
        assert_eq!(reject, SnapshotReject::TooLarge { bytes: big });
        assert!(reject.message().contains("without truncation"));
    }

    #[test]
    fn estimate_grows_with_content() {
        let config = DownloadConfig::default();
        let small = estimated_bytes("b", "SHARE", &config, &[item(&config)]);
        let big_item = SnapshotItemView {
            video_id: "dQw4w9WgXcQ",
            title: &"x".repeat(500),
            author: None,
            thumbnail_url: Some("https://i.ytimg.com/vi/x"),
            config: &config,
        };
        let big = estimated_bytes("b", "SHARE", &config, &[big_item]);
        assert!(big > small + 1_000);
    }
}
