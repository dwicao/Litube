//! Comment text linkification and count adjustment.
//! Ports of `comments/domain/CommentText.kt`, `CommentActions.kt` helpers
//! and the pure seek logic from `comments/CommentLinks.kt`.

use crate::navigation::{self, ContentLink};
use litube_core::url_policy::parse_url;

#[derive(Clone, Debug, PartialEq)]
pub enum CommentLink {
    Video { id: String, seconds: Option<i64> },
    Channel { id: String },
    External { url: String },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommentTextRun {
    pub text: String,
    pub link: Option<CommentLink>,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
}

/// http/https URLs with a host and no userinfo are safe link targets.
pub fn safe_comment_url(value: &str) -> Option<String> {
    let parsed = parse_url(value)?;
    if (parsed.scheme == "https" || parsed.scheme == "http")
        && !parsed.has_userinfo
        && !parsed.host.is_empty()
    {
        Some(value.to_string())
    } else {
        None
    }
}

pub fn comment_timestamp(value: &str) -> Option<i64> {
    let parts: Vec<i64> = value.split(':').map(|part| part.parse::<i64>()).collect::<Result<_, _>>().ok()?;
    match parts.len() {
        2 if parts[0] >= 0 && (0..=59).contains(&parts[1]) => Some(parts[0] * 60 + parts[1]),
        3 if parts[0] >= 0 && (0..=59).contains(&parts[1]) && (0..=59).contains(&parts[2]) => {
            Some(parts[0] * 3600 + parts[1] * 60 + parts[2])
        }
        _ => None,
    }
}

/// US-locale integer formatting with thousands separators (no locale crate).
pub fn format_us_count(value: i64) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{sign}{out}")
}

pub fn adjusted_comment_count(value: &str, delta: i64) -> String {
    if delta == 0 {
        return value.to_string();
    }
    let count: i64 = if value.trim().is_empty() {
        0
    } else {
        match value.replace(',', "").parse::<i64>() {
            Ok(parsed) => parsed,
            Err(_) => return value.to_string(),
        }
    };
    format_us_count((count + delta).max(0))
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Try a timestamp starting exactly at byte `start` (1-3 digits, colon,
/// 2 digits, optional :2 digits) with the Kotlin lookarounds.
fn timestamp_at(text: &str, start: usize) -> Option<(usize, i64)> {
    let bytes = text.as_bytes();
    // Lookbehind: previous char is not a word char or ':'.
    if start > 0 {
        let prev = text[..start].chars().last().unwrap();
        if is_word_char(prev) || prev == ':' {
            return None;
        }
    }
    let mut pos = start;
    let mut digits = 0usize;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() && digits < 3 {
        pos += 1;
        digits += 1;
    }
    if digits == 0 || pos >= bytes.len() || bytes[pos] != b':' {
        return None;
    }
    // First group must be 1..3 digits and not run into a 4th digit.
    if pos + 1 < bytes.len() && bytes[pos + 1].is_ascii_digit() {
        // handled by digit counting below for the minute group
    }
    let first_group = &text[start..pos];
    if first_group.len() > 3 {
        return None;
    }
    let mut end = pos + 1;
    let minute_start = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end - minute_start != 2 {
        return None;
    }
    // Optional :SS group.
    if end + 2 < bytes.len() && bytes[end] == b':' && bytes[end + 1].is_ascii_digit() && bytes[end + 2].is_ascii_digit() {
        let after = end + 3;
        let blocked = after < bytes.len()
            && (text[after..].chars().next().map_or(false, |c| is_word_char(c) || c == ':'));
        if !blocked {
            let seconds = comment_timestamp(&text[start..after])?;
            return Some((after, seconds));
        }
        // Third group malformed per lookahead: the two-part form still
        // matches its own lookahead only if ':' is not next — it is, so
        // the regex would try the longer alternative and fail here.
        return None;
    }
    let blocked = end < bytes.len()
        && text[end..].chars().next().map_or(false, |c| is_word_char(c) || c == ':');
    if blocked {
        return None;
    }
    let seconds = comment_timestamp(&text[start..end])?;
    Some((end, seconds))
}

fn url_token_at(text: &str, start: usize) -> Option<usize> {
    let rest = &text[start..];
    let lower_prefix: String = rest.chars().take(8).collect::<String>().to_ascii_lowercase();
    let scheme_len = if lower_prefix.starts_with("https://") {
        8
    } else if lower_prefix.starts_with("http://") {
        7
    } else {
        return None;
    };
    let _ = scheme_len;
    let mut end = start;
    for ch in text[start..].chars() {
        if ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '\'') {
            break;
        }
        end += ch.len_utf8();
    }
    if end > start { Some(end) } else { None }
}

struct MatchSpan {
    start: usize,
    end: usize,
    value: String,
    link: Option<CommentLink>,
}

fn find_next_link(text: &str, from: usize, video_id: Option<&str>) -> Option<MatchSpan> {
    let bytes = text.as_bytes();
    let mut i = from;
    while i < text.len() {
        if bytes[i].is_ascii_digit() {
            if let Some((end, seconds)) = timestamp_at(text, i) {
                if let Some(video) = video_id {
                    return Some(MatchSpan {
                        start: i,
                        end,
                        value: text[i..end].to_string(),
                        link: Some(CommentLink::Video { id: video.to_string(), seconds: Some(seconds) }),
                    });
                }
                // Without a video id a timestamp is not a link; keep scanning
                // after it (the Kotlin regex still consumes the match and
                // emits an unlinked run).
                return Some(MatchSpan {
                    start: i,
                    end,
                    value: text[i..end].to_string(),
                    link: None,
                });
            }
        }
        if url_token_at(text, i).is_some() {
            let token_end = url_token_at(text, i).unwrap();
            let raw = &text[i..token_end];
            let value = raw.trim_end_matches(|c| matches!(c, '.' | ',' | ';' | '!' | '?'));
            let link = safe_comment_url(value).map(|url| CommentLink::External { url });
            return Some(MatchSpan {
                start: i,
                end: token_end,
                value: value.to_string(),
                link,
            });
        }
        // Advance one char.
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

pub fn text_runs(body: &str, runs: &[CommentTextRun], video_id: Option<&str>) -> Vec<CommentTextRun> {
    let joined: String = runs.iter().map(|run| run.text.clone()).collect();
    let source: Vec<CommentTextRun> = if !runs.is_empty() && joined == body {
        runs.to_vec()
    } else {
        vec![CommentTextRun { text: body.to_string(), ..CommentTextRun::default() }]
    };
    let mut out = Vec::new();
    for run in source {
        if run.link.is_some() {
            out.push(run);
            continue;
        }
        let mut end = 0usize;
        while let Some(found) = find_next_link(&run.text, end, video_id) {
            if found.start > end {
                out.push(CommentTextRun { text: run.text[end..found.start].to_string(), ..run.clone() });
            }
            out.push(CommentTextRun { text: found.value.clone(), link: found.link.clone(), ..run.clone() });
            let match_text = &run.text[found.start..found.end];
            if found.value.len() < match_text.len() {
                out.push(CommentTextRun {
                    text: match_text[found.value.len()..].to_string(),
                    ..run.clone()
                });
            }
            end = found.end;
        }
        if end < run.text.len() {
            out.push(CommentTextRun { text: run.text[end..].to_string(), ..run.clone() });
        }
    }
    out
}

/// Pure seek logic from `CommentLinks.seekPosition`.
pub fn seek_position(
    link: &CommentLink,
    current_id: Option<&str>,
    duration_ms: i64,
    live: bool,
) -> Option<i64> {
    let video = match link {
        CommentLink::Video { id, seconds } => (id.clone(), *seconds),
        CommentLink::External { url } => match navigation::parse(url) {
            Some(ContentLink::Video { id, seconds }) => (id, seconds),
            _ => return None,
        },
        CommentLink::Channel { .. } => return None,
    };
    if current_id != Some(video.0.as_str()) || live {
        return None;
    }
    let seconds = video.1.filter(|s| *s >= 0 && *s <= i64::MAX / 1000)?;
    let position = seconds * 1000;
    Some(if duration_ms > 0 { position.min(duration_ms) } else { position })
}

/// Public URL for a comment link, mirroring `openCommentLink`'s URL choice.
pub fn link_url(link: &CommentLink) -> Option<String> {
    match link {
        CommentLink::Video { id, seconds } => {
            if id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
                let mut url = format!("https://www.youtube.com/watch?v={id}");
                if let Some(seconds) = seconds.filter(|s| *s >= 0) {
                    url.push_str(&format!("&t={seconds}"));
                }
                Some(url)
            } else {
                None
            }
        }
        CommentLink::Channel { id } => {
            if id.len() == 24
                && id.starts_with("UC")
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                Some(format!("https://www.youtube.com/channel/{id}"))
            } else {
                None
            }
        }
        CommentLink::External { url } => safe_comment_url(url),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_validate_ranges() {
        assert_eq!(comment_timestamp("0:00"), Some(0));
        assert_eq!(comment_timestamp("1:30"), Some(90));
        assert_eq!(comment_timestamp("1:02:03"), Some(3723));
        assert_eq!(comment_timestamp("1:99"), None);
        assert_eq!(comment_timestamp("1:02:99"), None);
        assert_eq!(comment_timestamp("-1:00"), None);
        assert_eq!(comment_timestamp("1:2:3:4"), None);
        assert_eq!(comment_timestamp("abc"), None);
    }

    #[test]
    fn count_adjustment_formats_us() {
        assert_eq!(adjusted_comment_count("1,234", 1), "1,235");
        assert_eq!(adjusted_comment_count("999", 1), "1,000");
        assert_eq!(adjusted_comment_count("0", -5), "0");
        assert_eq!(adjusted_comment_count("", 3), "3");
        assert_eq!(adjusted_comment_count("many", 1), "many");
        assert_eq!(adjusted_comment_count("many", 0), "many");
        assert_eq!(format_us_count(1_234_567), "1,234,567");
    }

    #[test]
    fn runs_linkify_urls_and_timestamps() {
        let runs = text_runs("see 1:30 and https://example.com/x.", &[], Some("dQw4w9WgXcQ"));
        let texts: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(texts, vec!["see ", "1:30", " and ", "https://example.com/x", "."]);
        assert_eq!(
            runs[1].link,
            Some(CommentLink::Video { id: "dQw4w9WgXcQ".to_string(), seconds: Some(90) })
        );
        assert_eq!(
            runs[3].link,
            Some(CommentLink::External { url: "https://example.com/x".to_string() })
        );
    }

    #[test]
    fn runs_without_video_leave_timestamps_plain() {
        let runs = text_runs("at 2:15 now", &[], None);
        assert!(runs.iter().all(|run| run.link.is_none()));
        let joined: String = runs.iter().map(|run| run.text.clone()).collect();
        assert_eq!(joined, "at 2:15 now");
    }

    #[test]
    fn provided_runs_win_and_linked_runs_pass_through() {
        let existing = vec![CommentTextRun {
            text: "preset ".to_string(),
            link: Some(CommentLink::External { url: "https://x.example".to_string() }),
            ..CommentTextRun::default()
        }];
        let runs = text_runs("preset ", &existing, Some("dQw4w9WgXcQ"));
        assert_eq!(runs.len(), 1);
        assert!(runs[0].link.is_some());
        // Mismatched provided runs fall back to the raw body.
        let runs = text_runs("other", &existing, None);
        assert_eq!(runs[0].text, "other");
    }

    #[test]
    fn seek_position_rules() {
        let link = CommentLink::Video { id: "dQw4w9WgXcQ".to_string(), seconds: Some(90) };
        assert_eq!(seek_position(&link, Some("dQw4w9WgXcQ"), 200_000, false), Some(90_000));
        assert_eq!(seek_position(&link, Some("dQw4w9WgXcQ"), 60_000, false), Some(60_000));
        assert_eq!(seek_position(&link, Some("other"), 0, false), None);
        assert_eq!(seek_position(&link, Some("dQw4w9WgXcQ"), 0, true), None);
        let external = CommentLink::External { url: "https://youtu.be/dQw4w9WgXcQ?t=5".to_string() };
        assert_eq!(seek_position(&external, Some("dQw4w9WgXcQ"), 0, false), Some(5_000));
        assert_eq!(seek_position(&CommentLink::Channel { id: "UCx".to_string() }, Some("x"), 0, false), None);
    }

    #[test]
    fn link_urls() {
        assert_eq!(
            link_url(&CommentLink::Video { id: "dQw4w9WgXcQ".to_string(), seconds: Some(12) }),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=12".to_string())
        );
        assert_eq!(link_url(&CommentLink::Video { id: "nope".to_string(), seconds: None }), None);
        assert_eq!(
            link_url(&CommentLink::Channel { id: "UC1234567890123456789012".to_string() }),
            Some("https://www.youtube.com/channel/UC1234567890123456789012".to_string())
        );
        assert_eq!(link_url(&CommentLink::External { url: "ftp://x".to_string() }), None);
    }
}
