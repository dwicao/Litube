//! Pure helpers from `data/media`: anonymous-home visitor cookies, the
//! recommendation menu endpoint bytes, library-source choice, resume
//! position conversion, rating vote mapping, and the one-response
//! subscriptions-browse handoff rules. Network/session work stays shell-side.

use crate::watch::VideoRating;

pub const CONSENT_COOKIE: &str = "SOCS=CAISEwgDEgk5NTA1MzE4OTQaAmVuIAEaBgiA7frSBg";

const ANONYMOUS_COOKIE_NAMES: [&str; 5] = [
    "VISITOR_INFO1_LIVE",
    "VISITOR_PRIVACY_METADATA",
    "YSC",
    "__Secure-ROLLOUT_TOKEN",
    "__Secure-YEC",
];

fn upsert<'a>(cookies: &mut Vec<(&'a str, &'a str)>, name: &'a str, value: &'a str) {
    if let Some(existing) = cookies.iter_mut().find(|(key, _)| *key == name) {
        existing.1 = value;
    } else {
        cookies.push((name, value));
    }
}

/// Merge stored + header cookies down to the anonymous allowlist.
/// Port of `anonymousVisitorCookie` in `AnonymousHomeIdentity.kt`.
pub fn anonymous_visitor_cookie(headers: &str, stored: Option<&str>) -> Option<String> {
    let stored = stored.unwrap_or("");
    // Owned strings keep the borrow checker out of the header scan below.
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut upsert_owned = |name: &str, value: &str, pairs: &mut Vec<(String, String)>| {
        if let Some(existing) = pairs.iter_mut().find(|(key, _)| key == name) {
            existing.1 = value.to_string();
        } else {
            pairs.push((name.to_string(), value.to_string()));
        }
    };
    for pair in stored.split(';') {
        let name = pair.split('=').next().unwrap_or("").trim();
        let value = pair.split_once('=').map_or("", |(_, rest)| rest).trim();
        if ANONYMOUS_COOKIE_NAMES.contains(&name) && !value.is_empty() {
            upsert_owned(name, value, &mut pairs);
        }
    }
    // Header scan mirroring (?:^|[\n,])\s*name=value matches.
    let bytes = headers.as_bytes();
    let mut starts: Vec<usize> = vec![0];
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' || *byte == b',' {
            starts.push(index + 1);
        }
    }
    for start in starts {
        let mut pos = start;
        while pos < bytes.len() && (bytes[pos] as char).is_whitespace() {
            pos += 1;
        }
        let name_start = pos;
        while pos < bytes.len()
            && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_' || bytes[pos] == b'-')
        {
            pos += 1;
        }
        if pos == name_start || pos >= bytes.len() || bytes[pos] != b'=' {
            continue;
        }
        let name = &headers[name_start..pos];
        pos += 1;
        let value_start = pos;
        while pos < bytes.len()
            && bytes[pos] != b';'
            && !(bytes[pos] as char).is_whitespace()
            && bytes[pos] != b','
        {
            pos += 1;
        }
        let value = &headers[value_start..pos];
        if ANONYMOUS_COOKIE_NAMES.contains(&name) && !value.is_empty() {
            upsert_owned(name, value, &mut pairs);
        }
    }
    let _ = &upsert;
    if !pairs.iter().any(|(name, _)| name == "VISITOR_INFO1_LIVE") {
        return None;
    }
    let mut rendered: Vec<String> = pairs.iter().map(|(name, value)| format!("{name}={value}")).collect();
    rendered.push(CONSENT_COOKIE.to_string());
    let joined = rendered.join("; ");
    if joined.len() <= 4096 { Some(joined) } else { None }
}

fn base64_url_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let mut buf = [0u8; 3];
        buf[..chunk.len()].copy_from_slice(chunk);
        let value = ((buf[0] as u32) << 16) | ((buf[1] as u32) << 8) | buf[2] as u32;
        out.push(ALPHABET[(value >> 18) as usize & 63] as char);
        out.push(ALPHABET[(value >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(value >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[value as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// TV's shared recommendation context-menu endpoint (panel id, base64url
/// params). Port of `recommendationMenuEndpoint`; menu READ only.
pub fn recommendation_menu_endpoint(video_id: &str) -> Option<(String, String)> {
    if video_id.len() != 11
        || !video_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    let browse_id = b"FEwhat_to_watch";
    let mut source: Vec<u8> = vec![8, 2, 18, browse_id.len() as u8];
    source.extend_from_slice(browse_id);
    let mut menu: Vec<u8> = vec![10, 11];
    menu.extend_from_slice(video_id.as_bytes());
    menu.extend_from_slice(&[32, 158, 1, 66, source.len() as u8]);
    menu.extend_from_slice(&source);
    let mut params: Vec<u8> = vec![250, 10, menu.len() as u8];
    params.extend_from_slice(&menu);
    Some(("PAcontext_menu".to_string(), base64_url_encode(&params)))
}

/// Library storage follows the session identity: the device store answers
/// when anonymous or signed out.
pub fn use_device_library(has_local: bool, signed_in: bool) -> bool {
    has_local && !signed_in
}

/// Fresh account resume seconds -> milliseconds, refusing out-of-range input.
pub fn resume_position_ms(resume_seconds: Option<i64>) -> Option<i64> {
    resume_seconds
        .filter(|seconds| *seconds >= 0 && *seconds <= i64::MAX / 1000)
        .map(|seconds| seconds * 1000)
}

/// Server vote applied for a desired rating given the previous rating.
pub fn vote_for(rating: VideoRating, previous: VideoRating) -> &'static str {
    match rating {
        VideoRating::Like => "LIKE",
        VideoRating::Dislike => "DISLIKE",
        VideoRating::None => {
            if previous == VideoRating::Dislike {
                "UNDISLIKE"
            } else {
                "UNLIKE"
            }
        }
    }
}

/// Expected server state after the write.
pub fn expected_rating_state(rating: VideoRating) -> &'static str {
    match rating {
        VideoRating::Like => "LIKE",
        VideoRating::Dislike => "DISLIKE",
        VideoRating::None => "INDIFFERENT",
    }
}

pub fn is_recognized_rating(state: &str) -> bool {
    matches!(state, "LIKE" | "DISLIKE" | "INDIFFERENT")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowseConsumer {
    Feed,
    Directory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowseKey {
    pub account: Option<String>,
    pub token: Option<String>,
    pub behalf: Option<String>,
    pub generation: i64,
    pub visitor: Option<String>,
    pub language: String,
    pub region: String,
}

struct Pending {
    key: BrowseKey,
    consumer: BrowseConsumer,
    completed_at: Option<i64>,
}

/// One-response handoff between the independent feed and directory initial
/// reads: each response serves each consumer only once; a completed pair
/// stays joinable for one second.
#[derive(Default)]
pub struct SharedSubscriptionsBrowse {
    pending: Option<Pending>,
}

impl SharedSubscriptionsBrowse {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns true when the caller owns the read (no joinable pending pair).
    pub fn acquire(&mut self, consumer: BrowseConsumer, key: BrowseKey, now_ms: i64) -> bool {
        let joinable = self.pending.as_ref().map_or(false, |pending| {
            pending.key == key
                && pending.consumer != consumer
                && pending
                    .completed_at
                    .map_or(true, |end| (0..=1_000).contains(&(now_ms - end)))
        });
        if joinable {
            self.pending = None;
            false
        } else {
            self.pending = Some(Pending { key, consumer, completed_at: None });
            true
        }
    }

    pub fn complete(&mut self, now_ms: i64) {
        if let Some(pending) = &mut self.pending {
            pending.completed_at = Some(now_ms);
        }
    }

    pub fn failed(&mut self) {
        self.pending = None;
    }

    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitor_cookie_merges_and_requires_live() {
        let merged = anonymous_visitor_cookie(
            "VISITOR_INFO1_LIVE=fresh, YSC=abc; OTHER=nope",
            Some("VISITOR_PRIVACY_METADATA=meta; JUNK=x"),
        )
        .unwrap();
        assert!(merged.contains("VISITOR_INFO1_LIVE=fresh"));
        assert!(merged.contains("VISITOR_PRIVACY_METADATA=meta"));
        assert!(merged.contains("YSC=abc"));
        assert!(!merged.contains("OTHER="));
        assert!(merged.ends_with(CONSENT_COOKIE));
        assert_eq!(anonymous_visitor_cookie("YSC=only", None), None);
        assert_eq!(anonymous_visitor_cookie("", None), None);
    }

    #[test]
    fn recommendation_endpoint_bytes() {
        let (panel, params) = recommendation_menu_endpoint("dQw4w9WgXcQ").unwrap();
        assert_eq!(panel, "PAcontext_menu");
        assert_eq!(params, "-golCgtkUXc0dzlXZ1hjUSCeAUITCAISD0ZFd2hhdF90b193YXRjaA==");
        assert_eq!(recommendation_menu_endpoint("short"), None);
        assert_eq!(recommendation_menu_endpoint("dQw4w9WgXc!"), None);
    }

    #[test]
    fn resume_and_library_rules() {
        assert_eq!(resume_position_ms(Some(90)), Some(90_000));
        assert_eq!(resume_position_ms(Some(-1)), None);
        assert_eq!(resume_position_ms(None), None);
        assert!(use_device_library(true, false));
        assert!(!use_device_library(true, true));
        assert!(!use_device_library(false, false));
    }

    #[test]
    fn rating_vote_mapping() {
        assert_eq!(vote_for(VideoRating::Like, VideoRating::None), "LIKE");
        assert_eq!(vote_for(VideoRating::Dislike, VideoRating::Like), "DISLIKE");
        assert_eq!(vote_for(VideoRating::None, VideoRating::Dislike), "UNDISLIKE");
        assert_eq!(vote_for(VideoRating::None, VideoRating::Like), "UNLIKE");
        assert_eq!(expected_rating_state(VideoRating::None), "INDIFFERENT");
        assert!(is_recognized_rating("LIKE"));
        assert!(!is_recognized_rating("MEH"));
    }

    fn key() -> BrowseKey {
        BrowseKey {
            account: None,
            token: None,
            behalf: None,
            generation: 1,
            visitor: Some("vis".to_string()),
            language: "en".to_string(),
            region: "US".to_string(),
        }
    }

    #[test]
    fn browse_pair_serves_each_consumer_once() {
        let mut browse = SharedSubscriptionsBrowse::new();
        assert!(browse.acquire(BrowseConsumer::Feed, key(), 1_000));
        // The other consumer joins the in-flight read.
        assert!(!browse.acquire(BrowseConsumer::Directory, key(), 1_100));
        assert!(!browse.has_pending());
        // After the pair is served, the next acquire owns again.
        assert!(browse.acquire(BrowseConsumer::Feed, key(), 1_200));
        browse.complete(1_500);
        // Within one second of completion the other consumer still joins.
        assert!(!browse.acquire(BrowseConsumer::Directory, key(), 2_400));
        assert!(browse.acquire(BrowseConsumer::Feed, key(), 2_500));
        browse.failed();
        assert!(!browse.has_pending());
        // Same consumer never joins its own read.
        assert!(browse.acquire(BrowseConsumer::Feed, key(), 3_000));
        assert!(browse.acquire(BrowseConsumer::Feed, key(), 3_100));
    }
}
