//! Tolerant session-config field extraction. Ports the accessor semantics
//! of `extractor/JsonSupport.kt` (strict string reads; tolerant object and
//! flag reads) for the scalar fields `YoutubeSessionProvider`'s
//! configuration identity and session build consume. Page scraping itself
//! (regex over watch-page HTML) stays shell-side.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionFields {
    pub player_js_url: String,
    pub client_version: String,
    pub client_name: String,
    pub delegated_session_id: String,
    pub user_session_id: String,
    pub datasync_id: String,
    /// Top-level VISITOR_DATA if present (even when empty), else the
    /// Innertube context visitorData; None when neither exists.
    pub visitor_data: Option<String>,
    pub logged_in: bool,
    pub is_premium: bool,
    pub has_client_context: bool,
}

/// Strict string read: numbers and booleans are not coerced.
fn text<'a>(object: &'a Value, key: &str) -> Option<&'a str> {
    object.get(key)?.as_str()
}

fn flag(object: &Value, key: &str, default: bool) -> bool {
    object.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub fn extract_fields(config_json: &str) -> Option<SessionFields> {
    let root: Value = serde_json::from_str(config_json).ok()?;
    if !root.is_object() {
        return None;
    }
    let client = root
        .get("INNERTUBE_CONTEXT")
        .and_then(|context| context.get("client"))
        .filter(|value| value.is_object());
    let text_or_empty = |key: &str| text(&root, key).unwrap_or("").to_string();
    Some(SessionFields {
        player_js_url: text_or_empty("PLAYER_JS_URL"),
        client_version: client
            .and_then(|c| text(c, "clientVersion"))
            .unwrap_or("")
            .to_string(),
        client_name: client
            .and_then(|c| text(c, "clientName"))
            .unwrap_or("")
            .to_string(),
        delegated_session_id: text_or_empty("DELEGATED_SESSION_ID"),
        user_session_id: text_or_empty("USER_SESSION_ID"),
        datasync_id: text_or_empty("DATASYNC_ID"),
        visitor_data: text(&root, "VISITOR_DATA")
            .map(str::to_string)
            .or_else(|| client.and_then(|c| text(c, "visitorData")).map(str::to_string)),
        logged_in: flag(&root, "LOGGED_IN", false),
        is_premium: flag(&root, "IS_PREMIUM", false),
        has_client_context: client.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_all_fields() {
        let json = r#"{
          "PLAYER_JS_URL": "https://www.youtube.com/s/player/abc/player_ias.vflset/en_US/base.js",
          "DELEGATED_SESSION_ID": "delegated-1",
          "USER_SESSION_ID": "user-1",
          "DATASYNC_ID": "sync||alt",
          "VISITOR_DATA": "visitor-top",
          "LOGGED_IN": true,
          "IS_PREMIUM": false,
          "INNERTUBE_CONTEXT": {"client": {"clientName": "WEB", "clientVersion": "2.2026", "visitorData": "visitor-ctx"}}
        }"#;
        let fields = extract_fields(json).expect("config object");
        assert_eq!(fields.player_js_url, "https://www.youtube.com/s/player/abc/player_ias.vflset/en_US/base.js");
        assert_eq!(fields.client_version, "2.2026");
        assert_eq!(fields.client_name, "WEB");
        assert_eq!(fields.delegated_session_id, "delegated-1");
        assert_eq!(fields.user_session_id, "user-1");
        assert_eq!(fields.datasync_id, "sync||alt");
        assert_eq!(fields.visitor_data.as_deref(), Some("visitor-top"));
        assert!(fields.logged_in && !fields.is_premium && fields.has_client_context);
    }

    #[test]
    fn visitor_fallback_chain_matches_kotlin() {
        let ctx_only = r#"{"INNERTUBE_CONTEXT":{"client":{"visitorData":"ctx-only"}}}"#;
        assert_eq!(extract_fields(ctx_only).unwrap().visitor_data.as_deref(), Some("ctx-only"));
        // Present-but-empty top-level wins over the context value (Kotlin Elvis).
        let empty_top = r#"{"VISITOR_DATA":"","INNERTUBE_CONTEXT":{"client":{"visitorData":"ctx"}}}"#;
        assert_eq!(extract_fields(empty_top).unwrap().visitor_data.as_deref(), Some(""));
        assert_eq!(extract_fields("{}").unwrap().visitor_data, None);
    }

    #[test]
    fn strict_and_tolerant_reads() {
        let json = r#"{"PLAYER_JS_URL":42,"LOGGED_IN":"yes","IS_PREMIUM":1,"INNERTUBE_CONTEXT":{"client":"nope"}}"#;
        let fields = extract_fields(json).expect("config object");
        assert_eq!(fields.player_js_url, "");
        assert!(!fields.logged_in && !fields.is_premium);
        assert!(!fields.has_client_context);
        assert_eq!(fields.client_version, "");
    }

    #[test]
    fn malformed_inputs_are_none() {
        assert!(extract_fields("not json").is_none());
        assert!(extract_fields("[1,2]").is_none());
        assert!(extract_fields("null").is_none());
    }
}
