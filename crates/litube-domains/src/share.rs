//! Share URL building. Ports of `share/VideoShare.kt`, `share/PlaylistShare.kt`
//! and the channel-URL rule from `share/ShareGateway.kt` (the chooser,
//! clipboard and toasts themselves stay shell-side).

fn is_video_id(s: &str) -> bool {
    s.len() == 11 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Fixture ids map to the public videos they stand in for.
fn fixture_id(video_id: &str) -> Option<&'static str> {
    Some(match video_id {
        "bunny" | "studio" | "workshop" | "short-1" | "short-4" | "short-7" => "aqz-KE-bpKQ",
        "dream" | "harbour" | "river" | "live" | "short-2" | "short-3" | "short-5" | "short-6" | "short-8" => {
            "TLkA0RELQ1g"
        }
        "sintel" | "meadow" | "orbit" => "eRsGyueVLvQ",
        _ => {
            if let Some(rest) = video_id.strip_prefix("live-") {
                let n: usize = rest.parse().ok()?;
                if !(1..=8).contains(&n) {
                    return None;
                }
                ["TLkA0RELQ1g", "eRsGyueVLvQ", "aqz-KE-bpKQ"][(n - 1) % 3]
            } else if let Some(rest) = video_id.strip_prefix("shorts-") {
                let n: usize = rest.parse().ok()?;
                if !(1..=12).contains(&n) {
                    return None;
                }
                ["aqz-KE-bpKQ", "TLkA0RELQ1g", "eRsGyueVLvQ"][(n - 1) % 3]
            } else {
                return None;
            }
        }
    })
}

/// Returns a public watch URL, or null rather than fabricating a link for
/// an unknown local id.
pub fn video_url_for(video_id: &str) -> Option<String> {
    let (before, after) = match video_id.split_once('-') {
        Some((before, after)) => (before, Some(after)),
        None => (video_id, None),
    };
    let category_base = if ["music", "gaming", "news", "sports"].contains(&before) {
        after
    } else {
        None
    };
    let resolved = match fixture_id(video_id) {
        Some(id) => id.to_string(),
        None => match category_base.and_then(fixture_id) {
            Some(id) => id.to_string(),
            None => {
                if is_video_id(video_id) {
                    return Some(format!("https://youtu.be/{video_id}"));
                }
                return None;
            }
        },
    };
    Some(format!("https://youtu.be/{resolved}"))
}

pub fn playlist_url_for(playlist_id: &str) -> Option<String> {
    let suffix = playlist_id.strip_prefix("PL")?;
    if (14..=32).contains(&suffix.len())
        && suffix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        && playlist_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        Some(format!("https://www.youtube.com/playlist?list={playlist_id}"))
    } else {
        None
    }
}

pub fn channel_url_for(channel_id: &str) -> Option<String> {
    if channel_id.trim().is_empty() {
        return None;
    }
    if let Some(handle) = channel_id.strip_prefix('@') {
        Some(format!("https://www.youtube.com/@{handle}"))
    } else {
        Some(format!("https://www.youtube.com/channel/{channel_id}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_share_urls() {
        assert_eq!(video_url_for("bunny").unwrap(), "https://youtu.be/aqz-KE-bpKQ");
        assert_eq!(video_url_for("dQw4w9WgXcQ").unwrap(), "https://youtu.be/dQw4w9WgXcQ");
        assert_eq!(video_url_for("music-bunny").unwrap(), "https://youtu.be/aqz-KE-bpKQ");
        assert_eq!(video_url_for("live-2").unwrap(), "https://youtu.be/eRsGyueVLvQ");
        assert_eq!(video_url_for("live-9"), None);
        assert_eq!(video_url_for("shorts-3").unwrap(), "https://youtu.be/eRsGyueVLvQ");
        assert_eq!(video_url_for("shorts-13"), None);
        assert_eq!(video_url_for("unknown-local"), None);
        assert_eq!(video_url_for(""), None);
    }

    #[test]
    fn playlist_and_channel_urls() {
        assert_eq!(
            playlist_url_for("PL12345678901234").unwrap(),
            "https://www.youtube.com/playlist?list=PL12345678901234"
        );
        assert_eq!(playlist_url_for("PLshort"), None);
        assert_eq!(playlist_url_for("XX12345678901234"), None);
        assert_eq!(
            channel_url_for("@handle").unwrap(),
            "https://www.youtube.com/@handle"
        );
        assert_eq!(
            channel_url_for("UCabc").unwrap(),
            "https://www.youtube.com/channel/UCabc"
        );
        assert_eq!(channel_url_for("  "), None);
        assert_eq!(channel_url_for(""), None);
    }
}
