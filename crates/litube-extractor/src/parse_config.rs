//! Page-config scraping: merge every `ytcfg.set({...})` object found in the
//! HTML, then derive the live/premium/challenge markers. Port of
//! `YoutubeSessionProvider.parseConfig` (plus its `jsonObjects` /
//! `objectPayloads` scanners). The returned JSON string is filtered to
//! CONFIG_FIELDS, exactly as the Kotlin version.

use serde_json::{Map, Value};

const CONFIG_FIELDS: [&str; 18] = [
    "INNERTUBE_CONTEXT",
    "INNERTUBE_API_KEY",
    "SESSION_INDEX",
    "DATASYNC_ID",
    "DELEGATED_SESSION_ID",
    "USER_SESSION_ID",
    "VISITOR_DATA",
    "LOGGED_IN",
    "IS_PREMIUM",
    "PLAYER_JS_URL",
    "WEB_PLAYER_CONTEXT_CONFIGS",
    "EXPERIMENT_FLAGS",
    "EXPERIMENTS_FORCED_FLAGS",
    "EVENT_ID",
    "_BG_CHALLENGE",
    "_BG_CHALLENGE_RAW",
    "_IS_LIVE",
    "_VIDEO_ID",
];

const MAX_CHALLENGE_CHARS: usize = 256 * 1024;

#[derive(Clone, Copy)]
enum Marker {
    YtcfgSet,
    PlayerResponse,
    InitialData,
    AtN,
}

fn is_regex_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

fn skip_space(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && is_regex_space(bytes[index]) {
        index += 1;
    }
    index
}

/// Byte index of the `{` opening a payload for one marker occurrence that
/// starts at `prefix_at` (the unit-marker literal), after the optional
/// whitespace/`=` the Kotlin regexes allow. None when the marker shape does
/// not match at this occurrence.
fn payload_start_at(html: &str, marker: Marker, prefix_at: usize) -> Option<usize> {
    let bytes = html.as_bytes();
    let mut index = match marker {
        Marker::YtcfgSet => prefix_at + "ytcfg.set(".len(),
        Marker::AtN => prefix_at + "window.ytAtN(".len(),
        Marker::PlayerResponse => prefix_at + "ytInitialPlayerResponse".len(),
        Marker::InitialData => prefix_at + "ytInitialData".len(),
    };
    if matches!(marker, Marker::PlayerResponse | Marker::InitialData) {
        index = skip_space(bytes, index);
        if bytes.get(index) != Some(&b'=') {
            return None;
        }
        index += 1;
    }
    index = skip_space(bytes, index);
    if bytes.get(index) == Some(&b'{') {
        Some(index)
    } else {
        None
    }
}

fn marker_literal(marker: Marker) -> &'static str {
    match marker {
        Marker::YtcfgSet => "ytcfg.set(",
        Marker::PlayerResponse => "ytInitialPlayerResponse",
        Marker::InitialData => "ytInitialData",
        Marker::AtN => "window.ytAtN(",
    }
}

/// All payload-start offsets for a marker, in page order.
fn payload_starts(html: &str, marker: Marker) -> Vec<usize> {
    let literal = marker_literal(marker);
    let mut starts = Vec::new();
    let mut from = 0usize;
    while let Some(found) = html.get(from..).and_then(|s| s.find(literal)) {
        let at = from + found;
        if let Some(start) = payload_start_at(html, marker, at) {
            starts.push(start);
            from = start + 1;
        } else {
            from = at + literal.len();
        }
    }
    starts
}

/// Brace-matching extraction ported from Kotlin `objectPayloads`: quotes
/// (single or double) suppress brace counting, backslash escapes the next
/// character inside a quote.
fn extract_object(html: &str, start: usize) -> Option<String> {
    let bytes = html.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut index = start;
    while index < bytes.len() {
        let c = bytes[index];
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
        } else {
            if c == b'"' || c == b'\'' {
                quote = Some(c);
            }
            if c == b'{' {
                depth += 1;
            }
            if c == b'}' {
                depth -= 1;
                if depth == 0 {
                    return Some(html[start..=index].to_string());
                }
            }
        }
        index += 1;
    }
    None
}

fn object_payloads(html: &str, marker: Marker) -> Vec<String> {
    payload_starts(html, marker)
        .into_iter()
        .filter_map(|start| extract_object(html, start))
        .collect()
}

fn json_objects(html: &str, marker: Marker) -> Vec<Map<String, Value>> {
    object_payloads(html, marker)
        .into_iter()
        .filter_map(|payload| {
            serde_json::from_str::<Value>(&payload)
                .ok()
                .and_then(|value| value.as_object().cloned())
        })
        .collect()
}

/// Tolerant member read: a missing or non-object member reads as empty.
fn obj_value(map: &Map<String, Value>, key: &str) -> Map<String, Value> {
    map.get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// Strict string read: numbers and booleans are not coerced.
fn text_of(map: &Map<String, Value>, key: &str) -> Option<String> {
    map.get(key).and_then(Value::as_str).map(str::to_string)
}

fn flag_of(map: &Map<String, Value>, key: &str, default: bool) -> bool {
    map.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// Scrapes the merged page config and returns it as a JSON object string,
/// filtered to CONFIG_FIELDS.
pub fn parse_config(html: &str) -> String {
    let mut merged: Map<String, Value> = Map::new();
    for source in json_objects(html, Marker::YtcfgSet) {
        for (key, value) in source {
            merged.insert(key, value);
        }
    }

    let player = json_objects(html, Marker::PlayerResponse).into_iter().next();
    if let Some(player) = &player {
        let details = obj_value(player, "videoDetails");
        merged.insert(
            "_IS_LIVE".to_string(),
            Value::Bool(flag_of(&details, "isLiveContent", false)),
        );
        if let Some(video_id) = text_of(&details, "videoId") {
            merged.insert("_VIDEO_ID".to_string(), Value::String(video_id));
        }
    }

    let initial = json_objects(html, Marker::InitialData).into_iter().next();
    if let Some(initial) = &initial {
        let logo = obj_value(
            &obj_value(
                &obj_value(&obj_value(initial, "topbar"), "desktopTopbarRenderer"),
                "logo",
            ),
            "topbarLogoRenderer",
        );
        let premium = text_of(&obj_value(&logo, "iconImage"), "iconType")
            .as_deref()
            == Some("YOUTUBE_PREMIUM_LOGO")
            || text_of(&logo, "tooltip")
                .unwrap_or_default()
                .to_lowercase()
                .contains("premium");
        if premium {
            merged.insert("IS_PREMIUM".to_string(), Value::Bool(true));
        }
    }

    // Only capture the argument, without evaluating page code. The challenge
    // is parsed later by the isolated, network-disabled runtime.
    if let Some(raw) = object_payloads(html, Marker::AtN).into_iter().next() {
        if raw.chars().count() <= MAX_CHALLENGE_CHARS {
            let challenge = serde_json::from_str::<Value>(&raw)
                .ok()
                .and_then(|value| value.as_object().cloned())
                .map(|root| obj_value(&obj_value(&root, "R"), "bgChallenge"))
                .filter(|challenge| !challenge.is_empty());
            match challenge {
                Some(challenge) => {
                    merged.insert("_BG_CHALLENGE".to_string(), Value::Object(challenge));
                }
                None => {
                    merged.insert("_BG_CHALLENGE_RAW".to_string(), Value::String(raw));
                }
            }
        }
    }

    let filtered: Map<String, Value> = merged
        .into_iter()
        .filter(|(key, _)| CONFIG_FIELDS.contains(&key.as_str()))
        .collect();
    Value::Object(filtered).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(html: &str) -> Value {
        serde_json::from_str(&parse_config(html)).unwrap()
    }

    #[test]
    fn merges_ytcfg_sets_and_filters_fields() {
        let html = concat!(
            "<script>ytcfg.set({\"INNERTUBE_API_KEY\":\"AIza\",\"JUNK\":1});</script>",
            "<script>ytcfg.set({\"VISITOR_DATA\":\"v1\",\"SESSION_INDEX\":0});</script>",
        );
        let out = parsed(html);
        assert_eq!(out["INNERTUBE_API_KEY"], "AIza");
        assert_eq!(out["VISITOR_DATA"], "v1");
        assert!(out.get("JUNK").is_none());
    }

    #[test]
    fn player_response_supplies_live_and_video_id() {
        let html = "var ytInitialPlayerResponse = {\"videoDetails\":{\"isLiveContent\":true,\"videoId\":\"dQw4w9WgXcQ\"}};";
        let out = parsed(html);
        assert_eq!(out["_IS_LIVE"], true);
        assert_eq!(out["_VIDEO_ID"], "dQw4w9WgXcQ");
    }

    #[test]
    fn braces_inside_strings_do_not_end_payloads() {
        let html = "ytcfg.set({\"INNERTUBE_API_KEY\":\"a{b}c\"});";
        assert_eq!(parsed(html)["INNERTUBE_API_KEY"], "a{b}c");
    }

    #[test]
    fn premium_logo_sets_is_premium() {
        let html = concat!(
            "ytInitialData = {\"topbar\":{\"desktopTopbarRenderer\":{\"logo\":",
            "{\"topbarLogoRenderer\":{\"iconImage\":{\"iconType\":\"YOUTUBE_PREMIUM_LOGO\"}}}}}};",
        );
        assert_eq!(parsed(html)["IS_PREMIUM"], true);
    }

    #[test]
    fn challenge_object_and_raw_fallback() {
        let object = parsed("window.ytAtN({\"R\":{\"bgChallenge\":{\"c\":\"x\"}}});");
        assert_eq!(object["_BG_CHALLENGE"]["c"], "x");
        let raw = parsed("window.ytAtN({\"R\": });");
        assert!(raw.get("_BG_CHALLENGE").is_none());
        assert_eq!(raw["_BG_CHALLENGE_RAW"], "{\"R\": }");
    }

    #[test]
    fn oversized_challenge_is_dropped() {
        let filler = "x".repeat(MAX_CHALLENGE_CHARS + 16);
        let html = format!("window.ytAtN({{\"R\":{{\"bgChallenge\":{{\"c\":\"{filler}\"}}}}}});");
        let out = parsed(&html);
        assert!(out.get("_BG_CHALLENGE").is_none());
        assert!(out.get("_BG_CHALLENGE_RAW").is_none());
    }

    #[test]
    fn malformed_payloads_are_skipped() {
        let html = "ytcfg.set({\"INNERTUBE_API_KEY\":});ytcfg.set({\"INNERTUBE_API_KEY\":\"ok\"});";
        assert_eq!(parsed(html)["INNERTUBE_API_KEY"], "ok");
    }
}
