//! Share / open-with text parsing into a download target. Does not enqueue.
//! Port of `com.hhst.youtubelite.downloader.core.DownloadShareParser` and
//! its `DownloadShareOnce` double-delivery guard.

use litube_core::{page_kind, url_policy};
use litube_extractor::video_id;

pub const EXTRA_PENDING_PLAYLIST: &str = "download_pending_playlist";
pub const EXTRA_CONSUMED: &str = "download_share_consumed";
pub const ACTION_SEND: &str = "android.intent.action.SEND";
pub const ACTION_VIEW: &str = "android.intent.action.VIEW";

#[derive(Clone, Debug, PartialEq)]
pub enum DownloadShareTarget {
    Video { video_id: String, url: String, title: Option<String> },
    Playlist { url: String, list_id: Option<String> },
}

impl DownloadShareTarget {
    pub fn dedupe_key(&self) -> String {
        match self {
            DownloadShareTarget::Video { video_id, .. } => format!("v:{video_id}"),
            DownloadShareTarget::Playlist { url, list_id } => {
                format!("p:{}", list_id.as_deref().unwrap_or(url))
            }
        }
    }

    pub fn url(&self) -> &str {
        match self {
            DownloadShareTarget::Video { url, .. } => url,
            DownloadShareTarget::Playlist { url, .. } => url,
        }
    }
}

fn scan_urls(candidate: &str) -> Vec<String> {
    let bytes = candidate.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let rest = &candidate[i..];
        let scheme_len = if rest.starts_with("https://") {
            8
        } else if rest.starts_with("http://") {
            7
        } else {
            i += 1;
            continue;
        };
        let start = i;
        let mut end = start;
        while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
            end += 1;
        }
        let mut token = &candidate[start..end];
        while token.len() > scheme_len
            && token.chars().last().map_or(false, |c| ".,;:!?)".contains(c))
        {
            token = &token[..token.len() - 1];
        }
        if token.len() > scheme_len {
            out.push(token.to_string());
        }
        i = end.max(start + 1);
    }
    out
}

pub fn extract_url(candidate: Option<&str>) -> Option<String> {
    let candidate = candidate?;
    if candidate.trim().is_empty() {
        return None;
    }
    for url in scan_urls(candidate) {
        if url_policy::is_allowed_url(Some(&url)) && page_kind::of(Some(&url)) != "unknown" {
            return Some(url);
        }
    }
    let trimmed = candidate.trim();
    if url_policy::is_allowed_url(Some(trimmed)) && page_kind::of(Some(trimmed)) != "unknown" {
        Some(trimmed.to_string())
    } else {
        None
    }
}

pub fn playlist_id(url: Option<&str>) -> Option<String> {
    let url = url?;
    if url.trim().is_empty() {
        return None;
    }
    let cut = url.split('#').next().unwrap_or(url);
    let marker = "list=";
    let mut from = 0usize;
    while let Some(rel) = cut[from..].find(marker) {
        let at = from + rel;
        let before_ok = at > 0 && matches!(cut.as_bytes()[at - 1], b'?' | b'&');
        if before_ok {
            let value = &cut[at + marker.len()..];
            let value = value.split('&').next().unwrap_or("");
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
        from = at + marker.len();
    }
    None
}

pub fn is_playlist_only(url: Option<&str>) -> bool {
    let Some(url) = url else { return false };
    if url.trim().is_empty() {
        return false;
    }
    if video_id::parse(Some(url)).is_some() {
        return false;
    }
    if !url_policy::is_allowed_url(Some(url)) {
        return false;
    }
    if playlist_id(Some(url)).is_some() {
        return true;
    }
    let kind = page_kind::of(Some(url));
    kind == "playlist" || kind.starts_with("playlist/")
}

pub fn same_playlist(a: Option<&str>, b: Option<&str>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    if a.trim().is_empty() || b.trim().is_empty() {
        return false;
    }
    if let (Some(id_a), Some(id_b)) = (playlist_id(Some(a)), playlist_id(Some(b))) {
        if id_a == id_b {
            return true;
        }
    }
    a.split('#').next().unwrap_or(a) == b.split('#').next().unwrap_or(b)
}

pub fn parse(
    action: Option<&str>,
    extra_text: Option<&str>,
    data_string: Option<&str>,
) -> Option<DownloadShareTarget> {
    let candidate = match action {
        Some(ACTION_SEND) => extra_text,
        Some(ACTION_VIEW) => data_string.or(extra_text),
        _ => extra_text.or(data_string),
    }?;
    let url = extract_url(Some(candidate))?;
    if let Some(video_id) = video_id::parse(Some(&url)) {
        return Some(DownloadShareTarget::Video { video_id, url, title: None });
    }
    if is_playlist_only(Some(&url)) {
        let list_id = playlist_id(Some(&url));
        return Some(DownloadShareTarget::Playlist { url, list_id });
    }
    None
}

/// Same share delivered twice (onCreate + onNewIntent, or a double tap) must
/// not open two confirm sheets. A later share of the same URL still works
/// after the window.
#[derive(Default)]
pub struct ShareOnce {
    last_key: Option<String>,
    last_at: i64,
}

impl ShareOnce {
    pub const WINDOW_MS: i64 = 3_000;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn consume(&mut self, key: &str, now: i64) -> bool {
        let previous = self.last_key.clone();
        let elapsed = now.wrapping_sub(self.last_at);
        if previous.as_deref() == Some(key) && (0..Self::WINDOW_MS).contains(&elapsed) {
            return false;
        }
        self.last_key = Some(key.to_string());
        self.last_at = now;
        true
    }

    pub fn reset(&mut self) {
        self.last_key = None;
        self.last_at = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WATCH: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
    const PLAYLIST: &str = "https://www.youtube.com/playlist?list=PLabc123";

    #[test]
    fn extracts_url_from_prose() {
        assert_eq!(extract_url(Some(&format!("watch this {WATCH} later"))).unwrap(), WATCH);
        assert_eq!(extract_url(Some(WATCH)).unwrap(), WATCH);
        assert_eq!(
            extract_url(Some(&format!("see {WATCH}."))).unwrap(),
            WATCH
        );
        assert_eq!(extract_url(None), None);
        assert_eq!(extract_url(Some("no links here")), None);
        assert_eq!(extract_url(Some("https://evil.example/watch?v=dQw4w9WgXcQ")), None);
    }

    #[test]
    fn playlist_detection() {
        assert_eq!(playlist_id(Some(PLAYLIST)).unwrap(), "PLabc123");
        assert_eq!(playlist_id(Some(WATCH)), None);
        assert_eq!(playlist_id(None), None);
        assert!(is_playlist_only(Some(PLAYLIST)));
        assert!(is_playlist_only(Some("https://www.youtube.com/playlist")));
        assert!(!is_playlist_only(Some(WATCH)));
        assert!(!is_playlist_only(Some("https://evil.example/playlist?list=x")));
        assert!(!is_playlist_only(None));
    }

    #[test]
    fn same_playlist_rules() {
        assert!(same_playlist(Some(PLAYLIST), Some(PLAYLIST)));
        assert!(same_playlist(
            Some("https://www.youtube.com/watch?v=a&list=PL1"),
            Some("https://www.youtube.com/playlist?list=PL1")
        ));
        assert!(!same_playlist(Some(PLAYLIST), Some(WATCH)));
        assert!(!same_playlist(None, Some(PLAYLIST)));
        assert!(!same_playlist(Some(""), Some(PLAYLIST)));
    }

    #[test]
    fn parse_actions() {
        let target = parse(Some(ACTION_SEND), Some(WATCH), None).unwrap();
        assert_eq!(target.dedupe_key(), "v:dQw4w9WgXcQ");
        assert_eq!(target.url(), WATCH);
        let target = parse(Some(ACTION_VIEW), None, Some(PLAYLIST)).unwrap();
        assert_eq!(target.dedupe_key(), "p:PLabc123");
        let target = parse(None, Some(WATCH), None).unwrap();
        assert_eq!(target.url(), WATCH);
        assert_eq!(parse(Some(ACTION_SEND), None, None), None);
        assert_eq!(parse(None, Some("hello"), None), None);
        // A watch URL that also carries a list is a video target.
        let target = parse(None, Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL1"), None).unwrap();
        assert!(matches!(target, DownloadShareTarget::Video { .. }));
    }

    #[test]
    fn share_once_window() {
        let mut once = ShareOnce::new();
        assert!(once.consume("v:x", 10_000));
        assert!(!once.consume("v:x", 11_000));
        assert!(!once.consume("v:x", 12_999));
        assert!(once.consume("v:x", 13_000));
        assert!(once.consume("v:y", 13_100));
        once.reset();
        assert!(once.consume("v:y", 13_200));
    }

    #[test]
    fn view_data_and_send_extra_agree() {
        let from_send =
            parse(Some(ACTION_SEND), Some("https://youtu.be/dQw4w9WgXcQ"), None).unwrap();
        let from_view =
            parse(Some(ACTION_VIEW), None, Some("https://youtu.be/dQw4w9WgXcQ")).unwrap();
        assert_eq!(from_send.dedupe_key(), from_view.dedupe_key());
    }
}
