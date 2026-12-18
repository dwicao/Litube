//! Stream-client definitions and playback-demand keys. Port of the pure
//! data/rules in `extractor/MediaPlan.kt` (`StreamClient`, `PlaybackDemand`).
//! Fixed user agents minted by the youtubeapi library (`playerUserAgent`)
//! stay shell-side: rows the library supplies carry `fixed_user_agent:
//! None` here (the shell's session/library decides), and only the literal
//! Android-VR agent is data this repo owns.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamClientDef {
    pub name: &'static str,
    pub client_name: &'static str,
    pub client_id: i64,
    pub version: &'static str,
    pub fixed_user_agent: Option<&'static str>,
    pub supports_cookies: bool,
    pub requires_gvs: bool,
}

pub const STREAM_CLIENTS: [StreamClientDef; 7] = [
    StreamClientDef {
        name: "VISIONOS",
        client_name: "VISIONOS",
        client_id: 101,
        version: "1.02",
        fixed_user_agent: None,
        supports_cookies: false,
        requires_gvs: false,
    },
    StreamClientDef {
        name: "WEB",
        client_name: "WEB",
        client_id: 1,
        version: "2.20260708.00.00",
        fixed_user_agent: None,
        supports_cookies: true,
        requires_gvs: true,
    },
    StreamClientDef {
        name: "WEB_EMBED",
        client_name: "WEB_EMBEDDED_PLAYER",
        client_id: 56,
        version: "2.20260708.00.00",
        fixed_user_agent: None,
        supports_cookies: true,
        requires_gvs: false,
    },
    StreamClientDef {
        name: "WEB_SAFARI",
        client_name: "WEB",
        client_id: 1,
        version: "2.20260708.00.00",
        fixed_user_agent: None,
        supports_cookies: true,
        requires_gvs: true,
    },
    StreamClientDef {
        name: "TV",
        client_name: "TVHTML5",
        client_id: 7,
        version: "5.20260707",
        fixed_user_agent: None,
        supports_cookies: true,
        requires_gvs: false,
    },
    StreamClientDef {
        name: "ANDROID_VR",
        client_name: "ANDROID",
        client_id: 3,
        version: "21.03.36",
        fixed_user_agent: Some(
            "com.google.android.youtube/21.03.36 (Linux; U; Android 16; US) gzip",
        ),
        supports_cookies: false,
        requires_gvs: false,
    },
    StreamClientDef {
        name: "TV_TIZEN",
        client_name: "TVHTML5",
        client_id: 7,
        version: "5.20260707",
        fixed_user_agent: None,
        supports_cookies: true,
        requires_gvs: false,
    },
];

/// First entry whose enum name or client name matches (Kotlin `byName`).
pub fn by_name(name: &str) -> Option<&'static StreamClientDef> {
    STREAM_CLIENTS
        .iter()
        .find(|client| client.name == name || client.client_name == name)
}

pub fn web_tokens(client: &StreamClientDef) -> bool {
    client.client_name.starts_with("WEB")
}

pub fn user_agent<'a>(client: &StreamClientDef, session_user_agent: &'a str) -> &'a str {
    client.fixed_user_agent.unwrap_or(session_user_agent)
}

/// WEB/WEB_SAFARI prefer the session's web client version when known.
pub fn version<'a>(client: &StreamClientDef, session_web_version: Option<&'a str>) -> &'a str {
    match (client.name, session_web_version) {
        ("WEB" | "WEB_SAFARI", Some(session_version)) => session_version,
        _ => client.version,
    }
}

/// `PlaybackDemand.cacheKey()`: height, audio track (or "null"), audio-only
/// flag, then the sorted codec prefixes.
pub fn playback_demand_cache_key(
    height: i64,
    audio_track: Option<&str>,
    audio_only: bool,
    video_codec_prefixes: &[&str],
) -> String {
    let mut prefixes: Vec<&str> = video_codec_prefixes.to_vec();
    prefixes.sort_unstable();
    format!(
        "{}:{}:{}:{}",
        height,
        audio_track.unwrap_or("null"),
        audio_only,
        prefixes.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(name: &str) -> &'static StreamClientDef {
        by_name(name).expect("known client")
    }

    #[test]
    fn table_shape_matches_kotlin() {
        assert_eq!(STREAM_CLIENTS.len(), 7);
        let vr = client("ANDROID_VR");
        assert_eq!(vr.client_name, "ANDROID");
        assert_eq!(vr.client_id, 3);
        assert_eq!(vr.version, "21.03.36");
        assert_eq!(
            vr.fixed_user_agent,
            Some("com.google.android.youtube/21.03.36 (Linux; U; Android 16; US) gzip")
        );
        assert!(!vr.supports_cookies && !vr.requires_gvs);
        let web = client("WEB");
        assert_eq!((web.client_id, web.supports_cookies, web.requires_gvs), (1, true, true));
    }

    #[test]
    fn by_name_matches_name_then_client_name_first() {
        assert_eq!(client("WEB").name, "WEB");
        // Shared client names resolve to the first entry, as in Kotlin.
        assert_eq!(client("TVHTML5").name, "TV");
        assert_eq!(client("ANDROID").name, "ANDROID_VR");
        assert_eq!(client("WEB_EMBEDDED_PLAYER").name, "WEB_EMBED");
        assert_eq!(client("WEB_SAFARI").name, "WEB_SAFARI");
        assert!(by_name("NOPE").is_none());
    }

    #[test]
    fn web_tokens_and_user_agent_rules() {
        assert!(web_tokens(client("WEB")));
        assert!(web_tokens(client("WEB_EMBED")));
        assert!(web_tokens(client("WEB_SAFARI")));
        assert!(!web_tokens(client("TV")));
        assert!(!web_tokens(client("ANDROID_VR")));
        assert_eq!(user_agent(client("WEB"), "session-ua"), "session-ua");
        assert!(user_agent(client("ANDROID_VR"), "session-ua").starts_with("com.google.android.youtube/"));
    }

    #[test]
    fn version_override_only_for_web_clients() {
        assert_eq!(version(client("WEB"), Some("9.9")), "9.9");
        assert_eq!(version(client("WEB_SAFARI"), Some("9.9")), "9.9");
        assert_eq!(version(client("WEB"), None), "2.20260708.00.00");
        assert_eq!(version(client("TV"), Some("9.9")), "5.20260707");
    }

    #[test]
    fn demand_cache_key_shape() {
        assert_eq!(
            playback_demand_cache_key(720, None, false, &["vp9", "avc"]),
            "720:null:false:avc,vp9"
        );
        assert_eq!(
            playback_demand_cache_key(1080, Some("en.2"), true, &[]),
            "1080:en.2:true:"
        );
    }
}
