//! Video-ID and start-position parsing.
//! Port of `com.hhst.youtubelite.extractor.VideoId` (hand-rolled scanning
//! instead of regex; same accepted shapes).

/// Thumbnail host, single-sourced with the thumbnail helper.
pub const THUMBNAIL_HOST: &str = "i.ytimg.com";

fn is_id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_bare_id(s: &str) -> bool {
    s.len() == 11 && s.bytes().all(is_id_byte)
}

const MARKERS: [&str; 8] = [
    "watch?v=",
    "youtu.be/",
    "shorts/",
    "embed/",
    "live/",
    "=v/",
    "/v/",
    "v=",
];

fn id_after(bytes: &[u8], start: usize) -> Option<String> {
    if start + 11 > bytes.len() {
        return None;
    }
    let slice = &bytes[start..start + 11];
    if slice.iter().all(|&b| is_id_byte(b)) {
        Some(String::from_utf8_lossy(slice).into_owned())
    } else {
        None
    }
}

pub fn parse(input: Option<&str>) -> Option<String> {
    let input = input?;
    if input.trim().is_empty() {
        return None;
    }
    let trimmed = input.trim();
    if is_bare_id(trimmed) {
        return Some(trimmed.to_string());
    }
    let bytes = trimmed.as_bytes();
    // `/u/<word>/` shape from the original regex.
    let mut best: Option<(usize, String)> = None;
    let consider = |pos: usize, id: String, best: &mut Option<(usize, String)>| {
        if best.as_ref().map_or(true, |(best_pos, _)| pos < *best_pos) {
            *best = Some((pos, id));
        }
    };
    for marker in MARKERS {
        let marker_bytes = marker.as_bytes();
        let mut from = 0usize;
        while from + marker_bytes.len() <= bytes.len() {
            match find_subslice(&bytes[from..], marker_bytes) {
                Some(rel) => {
                    let at = from + rel;
                    if let Some(id) = id_after(bytes, at + marker_bytes.len()) {
                        consider(at, id, &mut best);
                        break;
                    }
                    from = at + 1;
                }
                None => break,
            }
        }
    }
    // /u/<single word char>/<id>
    let mut i = 0usize;
    while i + 4 < bytes.len() {
        if &bytes[i..i + 3] == b"/u/"
            && (bytes[i + 3].is_ascii_alphanumeric() || bytes[i + 3] == b'_')
            && bytes[i + 4] == b'/'
        {
            if let Some(id) = id_after(bytes, i + 5) {
                consider(i, id, &mut best);
                break;
            }
        }
        i += 1;
    }
    best.map(|(_, id)| id)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub fn watch_url(video_id: &str) -> String {
    format!("https://www.youtube.com/watch?v={video_id}")
}

pub fn thumbnail_url(video_id: &str) -> String {
    format!("https://{THUMBNAIL_HOST}/vi/{video_id}/hqdefault.jpg")
}

/// Invalid `t=`/`start=` values are ignored so history resume can still apply.
pub fn start_position_ms(url: Option<&str>) -> Option<i64> {
    let url = url?;
    if url.trim().is_empty() {
        return None;
    }
    let raw = time_param(url)?;
    let seconds = parse_youtube_time_seconds(&raw)?;
    Some(seconds.wrapping_mul(1000))
}

fn time_param(url: &str) -> Option<String> {
    if let Some(v) = query_param(url, "t") {
        return Some(v);
    }
    if let Some(v) = query_param(url, "start") {
        return Some(v);
    }
    let hash_idx = url.find('#')?;
    let fragment = &url[hash_idx..];
    let marker = "t=";
    let mut from = 0usize;
    while let Some(rel) = fragment[from..].find(marker) {
        let at = from + rel;
        let before_ok = at > 0 && matches!(fragment.as_bytes()[at - 1], b'#' | b'&');
        if before_ok {
            let value = &fragment[at + marker.len()..];
            let value = value.split('&').next().unwrap_or("");
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
        from = at + marker.len();
    }
    None
}

fn query_param(url: &str, name: &str) -> Option<String> {
    let cut = url.split('#').next().unwrap_or(url);
    let mut best: Option<(usize, String)> = None;
    for prefix in ["?", "&"] {
        let needle = format!("{prefix}{name}=");
        if let Some(at) = cut.find(&needle) {
            let value_start = at + needle.len();
            let value = cut[value_start..].split('&').next().unwrap_or("");
            if !value.is_empty() && best.as_ref().map_or(true, |(best_at, _)| at < *best_at) {
                best = Some((at, value.to_string()));
            }
        }
    }
    best.map(|(_, v)| v)
}

fn parse_youtube_time_seconds(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(value) = trimmed.parse::<i64>() {
        return if value >= 0 { Some(value) } else { None };
    }
    parse_hms(trimmed)
}

fn parse_hms(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let mut total: i64 = 0;
    let mut components = 0usize;
    // Optional (\d+)h then (\d+)m, mirroring ^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s?)?$
    for (unit, factor) in [(b'h', 3600i64), (b'm', 60i64)] {
        if let Some(n) = digits_len(bytes, pos) {
            if pos + n < bytes.len() && bytes[pos + n] == unit {
                total = total.wrapping_add(group_value(&bytes[pos..pos + n]).wrapping_mul(factor));
                pos += n + 1;
                components += 1;
            }
        }
    }
    if let Some(n) = digits_len(bytes, pos) {
        let mut consumed = pos + n;
        if consumed < bytes.len() && bytes[consumed] == b's' {
            consumed += 1;
        }
        if consumed != bytes.len() {
            return None;
        }
        total = total.wrapping_add(group_value(&bytes[pos..pos + n]));
        components += 1;
        pos = consumed;
    }
    if components == 0 || pos != bytes.len() {
        return None;
    }
    Some(total)
}

fn digits_len(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut n = 0;
    while pos + n < bytes.len() && bytes[pos + n].is_ascii_digit() {
        n += 1;
    }
    if n == 0 { None } else { Some(n) }
}

fn group_value(digits: &[u8]) -> i64 {
    std::str::from_utf8(digits)
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bare_and_url_ids() {
        assert_eq!(parse(Some("dQw4w9WgXcQ")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("  dQw4w9WgXcQ  ")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=9")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("https://youtu.be/dQw4w9WgXcQ?si=x")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("https://www.youtube.com/shorts/dQw4w9WgXcQ")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("https://www.youtube.com/live/dQw4w9WgXcQ")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("https://www.youtube.com/embed/dQw4w9WgXcQ")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("https://www.youtube.com/v/dQw4w9WgXcQ")).unwrap(), "dQw4w9WgXcQ");
        assert_eq!(parse(Some("go?v=dQw4w9WgXcQ")).unwrap(), "dQw4w9WgXcQ");
    }

    #[test]
    fn rejects_non_ids() {
        assert_eq!(parse(None), None);
        assert_eq!(parse(Some("")), None);
        assert_eq!(parse(Some("   ")), None);
        assert_eq!(parse(Some("short")), None);
        assert_eq!(parse(Some("https://www.youtube.com/")), None);
        assert_eq!(parse(Some("https://www.youtube.com/watch?v=short")), None);
    }

    #[test]
    fn builds_urls() {
        assert_eq!(watch_url("abc"), "https://www.youtube.com/watch?v=abc");
        assert_eq!(thumbnail_url("abc"), "https://i.ytimg.com/vi/abc/hqdefault.jpg");
    }

    #[test]
    fn start_position_plain_and_hms() {
        assert_eq!(start_position_ms(Some("https://x/watch?v=a&t=90")), Some(90_000));
        assert_eq!(start_position_ms(Some("https://x/watch?start=45")), Some(45_000));
        assert_eq!(start_position_ms(Some("https://x/watch?t=1h2m3s")), Some(3_723_000));
        assert_eq!(start_position_ms(Some("https://x/watch?t=2m")), Some(120_000));
        assert_eq!(start_position_ms(Some("https://x/watch?t=30s")), Some(30_000));
        assert_eq!(start_position_ms(Some("https://x/watch?t=1h")), Some(3_600_000));
        assert_eq!(start_position_ms(Some("https://x/watch#t=15")), Some(15_000));
    }

    #[test]
    fn start_position_invalid_values() {
        assert_eq!(start_position_ms(None), None);
        assert_eq!(start_position_ms(Some("")), None);
        assert_eq!(start_position_ms(Some("https://x/watch")), None);
        assert_eq!(start_position_ms(Some("https://x/watch?t=")), None);
        assert_eq!(start_position_ms(Some("https://x/watch?t=-5")), None);
        assert_eq!(start_position_ms(Some("https://x/watch?t=abc")), None);
        assert_eq!(start_position_ms(Some("https://x/watch?t=12x")), None);
        assert_eq!(start_position_ms(Some("https://x/watch?t=1h2x")), None);
    }
}
