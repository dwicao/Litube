//! Gallery cache rules. Port of the pure parts of `gallery/GalleryImages.kt`:
//! the host allowlist, the ageing/size eviction plan for `clean()`, and the
//! decode sample-size doubling. Downloading/decoding itself stays shell-side.

use litube_core::url_policy::parse_url;

pub const MAX_AGE_MS: i64 = 86_400_000;
pub const MAX_TOTAL_BYTES: i64 = 64 * 1024 * 1024;
pub const MAX_DECODE_DIMENSION: i32 = 2048;

const ALLOWED_SUFFIXES: [&str; 3] = ["ggpht.com", "ytimg.com", "googleusercontent.com"];

pub fn allowed(url: &str) -> bool {
    let Some(parsed) = parse_url(url) else { return false };
    let host = parsed.host.to_ascii_lowercase();
    parsed.scheme == "https"
        && !parsed.has_userinfo
        && matches!(parsed.port, None | Some(443))
        && ALLOWED_SUFFIXES
            .iter()
            .any(|suffix| host == *suffix || host.ends_with(&format!(".{suffix}")))
}

/// One cached file: (name, last_modified_ms, length_bytes).
pub type CacheFile<'a> = (&'a str, i64, i64);

/// Names `clean()` would delete: first everything older than a day, then
/// oldest-first until the total fits the 64 MiB budget.
pub fn eviction_plan(files: &[CacheFile<'_>], now_ms: i64) -> Vec<String> {
    let mut sorted: Vec<&CacheFile<'_>> = files.iter().collect();
    sorted.sort_by_key(|file| file.1);
    let mut deleted: Vec<String> = Vec::new();
    let mut remaining: Vec<&&CacheFile<'_>> = Vec::new();
    for file in &sorted {
        if now_ms - file.1 > MAX_AGE_MS {
            deleted.push(file.0.to_string());
        } else {
            remaining.push(file);
        }
    }
    let mut total: i64 = remaining.iter().map(|file| file.2).sum();
    for file in remaining {
        if total > MAX_TOTAL_BYTES {
            total -= file.2;
            deleted.push(file.0.to_string());
        }
    }
    deleted
}

/// BitmapFactory-style sample size: double while either dimension, integer
/// divided by the current sample, still exceeds the decode cap.
pub fn sample_size(width: i32, height: i32) -> i32 {
    let mut size: i32 = 1;
    while width / size > MAX_DECODE_DIMENSION || height / size > MAX_DECODE_DIMENSION {
        size *= 2;
    }
    size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_hosts() {
        assert!(allowed("https://i.ytimg.com/vi/x/hqdefault.jpg"));
        assert!(allowed("https://yt3.ggpht.com/photo.jpg"));
        assert!(allowed("https://yt3.googleusercontent.com/photo.jpg"));
        assert!(!allowed("http://i.ytimg.com/x.jpg"));
        assert!(!allowed("https://evilggpht.com/x.jpg"));
        assert!(!allowed("https://i.ytimg.com:8443/x.jpg"));
        assert!(!allowed("https://user@i.ytimg.com/x.jpg"));
        assert!(!allowed("not a url"));
    }

    #[test]
    fn eviction_age_then_size() {
        let now = 100_000_000i64;
        let files: [CacheFile; 4] = [
            ("old", now - MAX_AGE_MS - 1, 10),
            ("big1", now - 2_000, 40 * 1024 * 1024),
            ("big2", now - 1_000, 40 * 1024 * 1024),
            ("fresh", now, 10),
        ];
        assert_eq!(eviction_plan(&files, now), vec!["old".to_string(), "big1".to_string()]);
        assert!(eviction_plan(&[("a", now, 1)], now).is_empty());
        assert!(eviction_plan(&[], now).is_empty());
    }

    #[test]
    fn sample_size_doubling() {
        assert_eq!(sample_size(1024, 768), 1);
        assert_eq!(sample_size(2048, 2048), 1);
        assert_eq!(sample_size(4096, 100), 2);
        assert_eq!(sample_size(8000, 8000), 4);
    }
}
