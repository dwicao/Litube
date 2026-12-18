//! Content deep-link parsing. Port of `navigation/ContentLink.kt`
//! (the Intent builders in `ContentNavigation.kt` stay in the shell).

use litube_core::url_policy::parse_url;

#[derive(Clone, Debug, PartialEq)]
pub enum ContentLink {
    Video { id: String, seconds: Option<i64> },
    Short { id: Option<String> },
    Playlist { id: String },
    Channel { id: String },
    Post { id: String },
    Search { query: String },
    Feed { name: String },
}

impl ContentLink {
    pub fn kind_name(&self) -> &'static str {
        match self {
            ContentLink::Video { .. } => "video",
            ContentLink::Short { .. } => "short",
            ContentLink::Playlist { .. } => "playlist",
            ContentLink::Channel { .. } => "channel",
            ContentLink::Post { .. } => "post",
            ContentLink::Search { .. } => "search",
            ContentLink::Feed { .. } => "feed",
        }
    }
}

fn is_id_chars(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn valid_video_id(id: Option<&str>) -> Option<String> {
    id.filter(|s| s.len() == 11 && is_id_chars(s)).map(str::to_string)
}

fn valid_playlist_id(id: Option<&str>) -> Option<String> {
    id.filter(|s| (2..=200).contains(&s.len()) && is_id_chars(s)).map(str::to_string)
}

fn valid_channel_id(id: &str) -> bool {
    id.len() == 24 && id.starts_with("UC") && is_id_chars(&id[2..])
}

/// Percent-decode one query component (`+` is a space, as in URLDecoder);
/// malformed escapes stay literal.
pub fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `t=`/`start=` values: plain seconds or `1h2m3s` with checked arithmetic.
pub fn timestamp(value: Option<&str>) -> Option<i64> {
    let value = value?;
    if let Ok(seconds) = value.parse::<i64>() {
        return if seconds >= 0 { Some(seconds) } else { None };
    }
    parse_hms_checked(value)
}

fn parse_hms_checked(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let mut parts = [0i64; 3];
    let mut any = false;
    for (slot, unit, factor) in [(0usize, b'h', 3600i64), (1, b'm', 60), (2, b's', 1)] {
        let start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos > start && pos < bytes.len() && bytes[pos] == unit {
            let digits = std::str::from_utf8(&bytes[start..pos]).ok()?;
            parts[slot] = digits.parse::<i64>().ok()?;
            let _ = factor;
            pos += 1;
            any = true;
        } else {
            // No digits (or no unit): rewind to the group start unless this
            // is the seconds slot, where bare trailing digits are allowed
            // only via the plain-seconds path above.
            pos = start;
            if slot == 2 && pos < bytes.len() {
                return None;
            }
        }
    }
    if !any || pos != bytes.len() {
        return None;
    }
    parts[0]
        .checked_mul(3600)
        .and_then(|h| h.checked_add(parts[1].checked_mul(60)?))
        .and_then(|sum| sum.checked_add(parts[2]))
}

const LINK_HOSTS: [&str; 5] = ["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com", "youtu.be"];

pub fn parse(value: &str) -> Option<ContentLink> {
    let parsed = parse_url(value)?;
    if parsed.scheme != "https"
        || parsed.has_userinfo
        || !matches!(parsed.port, None | Some(443))
    {
        return None;
    }
    let host = parsed.host.to_ascii_lowercase();
    if !LINK_HOSTS.contains(&host.as_str()) {
        return None;
    }
    let parts: Vec<&str> = parsed.path.split('/').filter(|s| !s.is_empty()).collect();
    let query: Vec<(String, String)> = parsed
        .query
        .split('&')
        .filter_map(|pair| {
            pair.split_once('=')
                .map(|(k, v)| (percent_decode(k), percent_decode(v)))
        })
        .collect();
    let query_get = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    let start_seconds = || timestamp(query_get("t").or_else(|| query_get("start")));
    let first = parts.first().copied();

    if host == "youtu.be" {
        return valid_video_id(first).map(|id| ContentLink::Video { id, seconds: start_seconds() });
    }
    match first {
        Some("watch") | Some("live") | Some("embed") => {
            let candidate = if first == Some("watch") {
                query_get("v")
            } else {
                parts.get(1).copied()
            };
            if let Some(id) = valid_video_id(candidate) {
                return Some(ContentLink::Video { id, seconds: start_seconds() });
            }
            valid_playlist_id(query_get("list")).map(|id| ContentLink::Playlist { id })
        }
        Some("shorts") => {
            if parts.len() == 1 {
                Some(ContentLink::Short { id: None })
            } else {
                valid_video_id(parts.get(1).copied()).map(|id| ContentLink::Short { id: Some(id) })
            }
        }
        Some("playlist") => valid_playlist_id(query_get("list")).map(|id| ContentLink::Playlist { id }),
        Some("channel") => parts
            .get(1)
            .copied()
            .filter(|id| valid_channel_id(id))
            .map(|id| ContentLink::Channel { id: id.to_string() }),
        Some(handle) if handle.starts_with('@') => {
            if (2..=100).contains(&handle.len()) {
                Some(ContentLink::Channel { id: handle.to_string() })
            } else {
                None
            }
        }
        Some("post") => parts
            .get(1)
            .copied()
            .filter(|id| (6..=200).contains(&id.len()) && is_id_chars(id))
            .map(|id| ContentLink::Post { id: id.to_string() }),
        Some("results") => query_get("search_query")
            .filter(|q| !q.trim().is_empty())
            .map(|q| ContentLink::Search { query: q.to_string() }),
        Some("feed") => match parts.get(1).copied() {
            Some(name @ ("subscriptions" | "history" | "playlists" | "you" | "library")) => {
                Some(ContentLink::Feed { name: name.to_string() })
            }
            _ => None,
        },
        None => Some(ContentLink::Feed { name: "home".to_string() }),
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_video_forms() {
        assert_eq!(
            parse("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=90"),
            Some(ContentLink::Video { id: "dQw4w9WgXcQ".to_string(), seconds: Some(90) })
        );
        assert_eq!(
            parse("https://youtu.be/dQw4w9WgXcQ?t=1h2m3s"),
            Some(ContentLink::Video { id: "dQw4w9WgXcQ".to_string(), seconds: Some(3723) })
        );
        assert_eq!(
            parse("https://m.youtube.com/live/dQw4w9WgXcQ"),
            Some(ContentLink::Video { id: "dQw4w9WgXcQ".to_string(), seconds: None })
        );
        assert_eq!(
            parse("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=PLabc"),
            Some(ContentLink::Video { id: "dQw4w9WgXcQ".to_string(), seconds: None })
        );
        // Watch without a valid v falls back to a playlist list param.
        assert_eq!(
            parse("https://www.youtube.com/watch?list=PLabc123"),
            Some(ContentLink::Playlist { id: "PLabc123".to_string() })
        );
    }

    #[test]
    fn parses_other_kinds() {
        assert_eq!(
            parse("https://www.youtube.com/shorts/dQw4w9WgXcQ"),
            Some(ContentLink::Short { id: Some("dQw4w9WgXcQ".to_string()) })
        );
        assert_eq!(parse("https://www.youtube.com/shorts"), Some(ContentLink::Short { id: None }));
        assert_eq!(
            parse("https://www.youtube.com/playlist?list=PLabc123"),
            Some(ContentLink::Playlist { id: "PLabc123".to_string() })
        );
        assert_eq!(
            parse("https://www.youtube.com/channel/UC1234567890123456789012"),
            Some(ContentLink::Channel { id: "UC1234567890123456789012".to_string() })
        );
        assert_eq!(
            parse("https://www.youtube.com/@somehandle"),
            Some(ContentLink::Channel { id: "@somehandle".to_string() })
        );
        assert_eq!(
            parse("https://www.youtube.com/post/UgkxAbCdEfGh"),
            Some(ContentLink::Post { id: "UgkxAbCdEfGh".to_string() })
        );
        assert_eq!(
            parse("https://www.youtube.com/results?search_query=lofi+beats"),
            Some(ContentLink::Search { query: "lofi beats".to_string() })
        );
        assert_eq!(
            parse("https://www.youtube.com/feed/subscriptions"),
            Some(ContentLink::Feed { name: "subscriptions".to_string() })
        );
        assert_eq!(parse("https://www.youtube.com/"), Some(ContentLink::Feed { name: "home".to_string() }));
    }

    #[test]
    fn rejects_non_links() {
        assert_eq!(parse("http://www.youtube.com/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(parse("https://evil.example/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(parse("https://www.youtube.com/watch?v=short"), None);
        assert_eq!(parse("https://www.youtube.com:8443/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(parse("https://user@youtube.com/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(parse("https://www.youtube.com/feed/unknown"), None);
        assert_eq!(parse("not a url"), None);
    }

    #[test]
    fn timestamp_rules() {
        assert_eq!(timestamp(Some("90")), Some(90));
        assert_eq!(timestamp(Some("-5")), None);
        assert_eq!(timestamp(Some("1h2m3s")), Some(3723));
        assert_eq!(timestamp(Some("2m")), Some(120));
        assert_eq!(timestamp(Some("45s")), Some(45));
        assert_eq!(timestamp(Some("1h30m")), Some(5400));
        assert_eq!(timestamp(Some("12x")), None);
        assert_eq!(timestamp(Some("")), None);
        assert_eq!(timestamp(None), None);
        assert_eq!(percent_decode("a+b%20c%zz"), "a b c%zz");
    }
}
