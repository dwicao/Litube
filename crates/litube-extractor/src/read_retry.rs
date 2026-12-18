//! Replay rules for extraction reads. Port of the decision logic in
//! `extractor/ExtractionReadRetry.kt`: only replay read endpoints; token
//! minting and account mutations are never replayed. The Kotlin shell maps
//! its IOException types onto [`TransportError`].

/// Simplified transport-error classification (shell maps Java exception
/// types and cause chains onto these).
#[derive(Clone, Debug, PartialEq)]
pub enum TransportError {
    Eof,
    UnknownHost,
    Connect,
    NoRouteToHost,
    Socket,
    /// Socket timeout (message may be anything).
    SocketTimeout,
    /// InterruptedIOException with message "timeout".
    InterruptedIoTimeout,
    /// SSLException; payload is the exception message, if any.
    Ssl(Option<String>),
    /// Plain IOException; payload is the exception message, if any.
    Io(Option<String>),
    /// Certificate / peer-unverified / protocol failures, interrupted
    /// threads, and "canceled"/"cancelled" messages: never transient.
    Blocked,
    Other,
}

const SSL_TRANSIENT_REASONS: [&str; 4] = [
    "connection closed",
    "connection reset",
    "unexpected end of stream",
    "peer shut down incorrectly",
];

fn is_transient_one(error: &TransportError) -> bool {
    match error {
        TransportError::Eof
        | TransportError::UnknownHost
        | TransportError::Connect
        | TransportError::NoRouteToHost
        | TransportError::Socket
        | TransportError::SocketTimeout
        | TransportError::InterruptedIoTimeout => true,
        TransportError::Ssl(message) => message.as_deref().map_or(false, |text| {
            let lower = text.to_ascii_lowercase();
            SSL_TRANSIENT_REASONS.iter().any(|reason| lower.contains(reason))
        }),
        TransportError::Io(message) => message
            .as_deref()
            .map_or(false, |text| text.to_ascii_lowercase().starts_with("unexpected end of stream")),
        TransportError::Blocked | TransportError::Other => false,
    }
}

/// Mirrors the Kotlin cause-chain walk (up to 12 causes): any blocker in the
/// chain wins over any transient cause.
pub fn is_transient_chain(chain: &[TransportError]) -> bool {
    if chain.iter().take(12).any(|error| matches!(error, TransportError::Blocked)) {
        return false;
    }
    chain.iter().take(12).any(is_transient_one)
}

fn path_and_host(url: &str) -> Option<(String, String)> {
    let after_scheme = url.split_once("://")?.1;
    let (authority, rest) = match after_scheme.find('/') {
        Some(index) => (&after_scheme[..index], &after_scheme[index..]),
        None => (after_scheme, ""),
    };
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host)
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let path = rest
        .split(|c| c == '?' || c == '#')
        .next()
        .unwrap_or("")
        .to_string();
    Some((host, path))
}

fn is_read_endpoint(method: &str, path: &str) -> bool {
    match method {
        "GET" => path == "/" || path == "/watch" || path.starts_with("/s/player/"),
        "POST" => matches!(
            path,
            "/youtubei/v1/player" | "/youtubei/v1/next" | "/youtubei/v1/reel/reel_item_watch"
        ),
        _ => false,
    }
}

pub fn allowed(method: &str, url: &str, chain: &[TransportError]) -> bool {
    let Some((host, path)) = path_and_host(url) else { return false };
    if !url.to_ascii_lowercase().starts_with("https://")
        || !matches!(host.as_str(), "www.youtube.com" | "youtubei.googleapis.com")
    {
        return false;
    }
    is_read_endpoint(method, &path) && is_transient_chain(chain)
}

/// Fixed labels only: never include signed URLs, request bodies or account headers.
pub fn stage(url: &str) -> &'static str {
    let Some((_, path)) = path_and_host(url) else { return "other" };
    match path.as_str() {
        "/youtubei/v1/player" => "player",
        "/youtubei/v1/next" => "next",
        "/youtubei/v1/reel/reel_item_watch" => "reel",
        "/" | "/watch" => "page",
        _ if path.starts_with("/s/player/") => "player-source",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_kinds_and_blockers() {
        assert!(is_transient_chain(&[TransportError::SocketTimeout]));
        assert!(is_transient_chain(&[TransportError::Io(Some(
            "Unexpected end of stream".to_string()
        ))]));
        assert!(is_transient_chain(&[TransportError::Ssl(Some(
            "Connection reset by peer".to_string()
        ))]));
        assert!(!is_transient_chain(&[TransportError::Ssl(Some("bad certificate".to_string()))]));
        assert!(!is_transient_chain(&[TransportError::SocketTimeout, TransportError::Blocked]));
        assert!(!is_transient_chain(&[TransportError::Other]));
        assert!(!is_transient_chain(&[]));
    }

    #[test]
    fn allowed_only_read_endpoints_on_youtube_hosts() {
        let chain = [TransportError::Connect];
        assert!(allowed("POST", "https://youtubei.googleapis.com/youtubei/v1/player", &chain));
        assert!(allowed("GET", "https://www.youtube.com/watch?v=x", &chain));
        assert!(allowed("GET", "https://www.youtube.com/s/player/abc.js", &chain));
        assert!(!allowed("POST", "https://youtubei.googleapis.com/youtubei/v1/bootstrap", &chain));
        assert!(!allowed("DELETE", "https://www.youtube.com/watch", &chain));
        assert!(!allowed("GET", "https://example.com/watch", &chain));
        assert!(!allowed("GET", "http://www.youtube.com/watch", &chain));
        assert!(!allowed("GET", "not a url", &chain));
        assert!(!allowed("POST", "https://youtubei.googleapis.com/youtubei/v1/player", &[TransportError::Blocked]));
    }

    #[test]
    fn stage_labels() {
        assert_eq!(stage("https://youtubei.googleapis.com/youtubei/v1/player?key=x"), "player");
        assert_eq!(stage("https://youtubei.googleapis.com/youtubei/v1/next"), "next");
        assert_eq!(stage("https://youtubei.googleapis.com/youtubei/v1/reel/reel_item_watch"), "reel");
        assert_eq!(stage("https://www.youtube.com/watch?v=x"), "page");
        assert_eq!(stage("https://www.youtube.com/s/player/deadbeef/player_ias.vflset/en_US/base.js"), "player-source");
        assert_eq!(stage("https://example.com/whatever"), "other");
        assert_eq!(stage("garbage"), "other");
    }
}
