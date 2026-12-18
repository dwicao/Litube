//! Page classification for YouTube URLs.
//! Port of `com.hhst.youtubelite.core.PageKind`.

use crate::url_policy::parse_url;
use crate::{YOUTUBE_DOMAIN, PAGE_HOME, PAGE_LIBRARY, PAGE_SHORTS, PAGE_SUBSCRIPTIONS, PAGE_WATCH};

/// Bottom-nav surfaces; each reuses one tab.
pub const NAV: [&str; 4] = [PAGE_HOME, PAGE_SHORTS, PAGE_SUBSCRIPTIONS, PAGE_LIBRARY];

/// Native player overlays watch, live and embed pages.
pub fn is_player_surface(kind: Option<&str>) -> bool {
    kind == Some(PAGE_WATCH)
}

pub fn is_shorts(url: Option<&str>) -> bool {
    of(url) == PAGE_SHORTS
}

pub fn of(url: Option<&str>) -> String {
    let Some(url) = url else { return "unknown".to_string() };
    if url.trim().is_empty() {
        return "unknown".to_string();
    }
    let Some(parsed) = parse_url(url) else { return "unknown".to_string() };
    let segments: Vec<&str> = parsed.path.split('/').filter(|s| !s.is_empty()).collect();
    from_host(&parsed.host, &segments)
}

fn is_youtube_host(host_lower: &str) -> bool {
    host_lower == YOUTUBE_DOMAIN || host_lower.ends_with(&format!(".{YOUTUBE_DOMAIN}"))
}

fn from_host(host: &str, segments: &[&str]) -> String {
    let lower = host.to_ascii_lowercase();
    if lower == "youtu.be" {
        return if segments.is_empty() { "unknown".to_string() } else { PAGE_WATCH.to_string() };
    }
    if !is_youtube_host(&lower) {
        return "unknown".to_string();
    }
    if segments.is_empty() {
        return PAGE_HOME.to_string();
    }
    let first = segments[0].to_ascii_lowercase();
    if first.starts_with('@') {
        return "@".to_string();
    }
    match first.as_str() {
        "shorts" => PAGE_SHORTS.to_string(),
        "watch" | "live" | "embed" => PAGE_WATCH.to_string(),
        "channel" => "channel".to_string(),
        "gaming" => "gaming".to_string(),
        "select_site" => "select_site".to_string(),
        "results" => "searching".to_string(),
        "feed" => {
            if segments.len() > 1 {
                match segments[1].to_ascii_lowercase().as_str() {
                    "subscriptions" => PAGE_SUBSCRIPTIONS.to_string(),
                    "library" => PAGE_LIBRARY.to_string(),
                    "history" => "history".to_string(),
                    "channels" => "channels".to_string(),
                    "playlists" => "playlists".to_string(),
                    _ => segments.join("/"),
                }
            } else {
                segments.join("/")
            }
        }
        _ => segments.join("/"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_watch_family() {
        assert_eq!(of(Some("https://www.youtube.com/watch?v=x")), PAGE_WATCH);
        assert_eq!(of(Some("https://www.youtube.com/live/abc")), PAGE_WATCH);
        assert_eq!(of(Some("https://www.youtube.com/embed/abc")), PAGE_WATCH);
        assert_eq!(of(Some("https://youtu.be/abc")), PAGE_WATCH);
        assert!(is_player_surface(Some(PAGE_WATCH)));
        assert!(!is_player_surface(Some(PAGE_HOME)));
        assert!(!is_player_surface(None));
    }

    #[test]
    fn classifies_nav_pages() {
        assert_eq!(of(Some("https://www.youtube.com/")), PAGE_HOME);
        assert_eq!(of(Some("https://www.youtube.com")), PAGE_HOME);
        assert_eq!(of(Some("https://www.youtube.com/shorts/abc")), PAGE_SHORTS);
        assert!(is_shorts(Some("https://m.youtube.com/shorts/x")));
        assert_eq!(of(Some("https://www.youtube.com/feed/subscriptions")), PAGE_SUBSCRIPTIONS);
        assert_eq!(of(Some("https://www.youtube.com/feed/library")), PAGE_LIBRARY);
        assert_eq!(of(Some("https://www.youtube.com/feed/history")), "history");
        assert_eq!(of(Some("https://www.youtube.com/feed/channels")), "channels");
        assert_eq!(of(Some("https://www.youtube.com/feed/playlists")), "playlists");
        assert_eq!(of(Some("https://www.youtube.com/feed")), "feed");
        assert_eq!(of(Some("https://www.youtube.com/feed/whatnot")), "feed/whatnot");
    }

    #[test]
    fn classifies_other_paths() {
        assert_eq!(of(Some("https://www.youtube.com/@somechannel")), "@");
        assert_eq!(of(Some("https://www.youtube.com/channel/UC123")), "channel");
        assert_eq!(of(Some("https://www.youtube.com/gaming")), "gaming");
        assert_eq!(of(Some("https://www.youtube.com/results?q=x")), "searching");
        assert_eq!(of(Some("https://www.youtube.com/playlist?list=x")), "playlist");
        assert_eq!(of(Some("https://www.youtube.com/select_site")), "select_site");
    }

    #[test]
    fn unknown_for_bad_input() {
        assert_eq!(of(None), "unknown");
        assert_eq!(of(Some("")), "unknown");
        assert_eq!(of(Some("  ")), "unknown");
        assert_eq!(of(Some("not a url")), "unknown");
        assert_eq!(of(Some("https://example.com/watch")), "unknown");
        assert_eq!(of(Some("https://youtu.be/")), "unknown");
        assert!(NAV.contains(&PAGE_HOME));
    }
}
