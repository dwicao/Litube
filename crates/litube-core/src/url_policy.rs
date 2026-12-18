//! Host allowlist for in-app navigation and WebView loads.
//! Port of `com.hhst.youtubelite.core.UrlPolicy`.

use crate::YOUTUBE_DOMAIN;

const ALLOWED_HOSTS: [&str; 8] = [
    YOUTUBE_DOMAIN,
    "youtu.be",
    "youtube.googleapis.com",
    "googlevideo.com",
    "ytimg.com",
    "googleusercontent.com",
    "apis.google.com",
    "gstatic.com",
];

const LOGIN_HOSTS: [&str; 4] = [
    "accounts.google",
    "accounts.youtube.com",
    "consent.google.com",
    "consent.youtube.com",
];

// Regional Google sign-in suffixes, enumerated from
// https://www.google.com/supported_domains (see the Kotlin original).
const LOGIN_TLDS: &str = "com ad ae com.af com.ag al am co.ao com.ar as at com.au az ba com.bd be bf bg com.bh bi bj \
com.bn com.bo com.br bs bt co.bw by com.bz ca cd cf cg ch ci co.ck cl cm cn com.co co.cr com.cu \
cv com.cy cz de dj dk dm com.do dz com.ec ee com.eg es com.et fi com.fj fm fr ga ge gg com.gh \
com.gi gl gm gr com.gt gy com.hk hn hr ht hu co.id ie co.il im co.in iq is it je com.jm jo \
co.jp co.ke com.kh ki kg co.kr com.kw kz la com.lb li lk co.ls lt lu lv com.ly co.ma md me mg \
mk ml com.mm mn com.mt mu mv mw com.mx com.my co.mz com.na com.ng com.ni ne nl no com.np nr nu \
co.nz com.om com.pa com.pe com.pg com.ph com.pk pl pn com.pr ps pt com.py com.qa ro ru rw \
com.sa com.sb sc se com.sg sh si sk com.sl sn so sm sr st com.sv td tg co.th com.tj tl tm tn to \
com.tr tt com.tw co.tz com.ua co.ug co.uk com.uy co.uz com.vc co.ve co.vi com.vn vu ws rs co.za \
co.zm co.zw cat";

pub struct ParsedUrl {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub has_userinfo: bool,
    pub path: String,
    /// Raw query string (between `?` and `#`), empty when absent.
    pub query: String,
    pub has_query: bool,
}

pub fn parse_url(url: &str) -> Option<ParsedUrl> {
    let (scheme, rest) = url.split_once("://")?;
    let first = scheme.chars().next()?;
    if !first.is_ascii_alphabetic()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
    {
        return None;
    }
    let auth_end = rest.find(|c| c == '/' || c == '?' || c == '#').unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    if authority.is_empty() {
        return None;
    }
    let after = &rest[auth_end..];
    let path = if let Some(stripped) = after.strip_prefix('/') {
        let end = stripped.find(|c| c == '?' || c == '#').unwrap_or(stripped.len());
        format!("/{}", &stripped[..end])
    } else {
        String::new()
    };
    let before_fragment = after.split('#').next().unwrap_or(after);
    let (has_query, query) = match before_fragment.split_once('?') {
        Some((_, q)) => (true, q.to_string()),
        None => (false, String::new()),
    };
    let (has_userinfo, hostport) = match authority.rsplit_once('@') {
        Some((_, hp)) => (true, hp),
        None => (false, authority),
    };
    let (host, port) = if let Some(stripped) = hostport.strip_prefix('[') {
        let close = stripped.find(']')?;
        let tail = &stripped[close + 1..];
        let parsed = if tail.is_empty() {
            None
        } else if let Some(ps) = tail.strip_prefix(':') {
            Some(ps.parse::<u16>().ok()?)
        } else {
            return None;
        };
        (stripped[..close].to_string(), parsed)
    } else if let Some((h, ps)) = hostport.split_once(':') {
        if ps.is_empty() {
            return None;
        }
        (h.to_string(), Some(ps.parse::<u16>().ok()?))
    } else {
        (hostport.to_string(), None)
    };
    if host.is_empty() {
        return None;
    }
    Some(ParsedUrl {
        scheme: scheme.to_ascii_lowercase(),
        host,
        port,
        has_userinfo,
        path,
        query,
        has_query,
    })
}

fn port_ok(port: Option<u16>) -> bool {
    matches!(port, None | Some(443))
}

fn is_youtube_host(host_lower: &str) -> bool {
    host_lower == YOUTUBE_DOMAIN || host_lower.ends_with(&format!(".{YOUTUBE_DOMAIN}"))
}

fn is_login_host(host_lower: &str) -> bool {
    if LOGIN_HOSTS.contains(&host_lower) {
        return true;
    }
    match host_lower.strip_prefix("accounts.google.") {
        Some(tld) => LOGIN_TLDS.split(' ').any(|known| known == tld),
        None => false,
    }
}

fn is_allowed_host(host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    let normalized = host.to_ascii_lowercase();
    if is_login_host(&normalized) {
        return true;
    }
    ALLOWED_HOSTS
        .iter()
        .any(|domain| normalized == *domain || normalized.ends_with(&format!(".{domain}")))
}

/// True for allowlisted https hosts (tab opens, JS bridge).
pub fn is_allowed_url(url: Option<&str>) -> bool {
    let Some(url) = url else { return false };
    if url.trim().is_empty() {
        return false;
    }
    match parse_url(url) {
        Some(parsed) => {
            parsed.scheme == "https"
                && !parsed.has_userinfo
                && port_ok(parsed.port)
                && is_allowed_host(&parsed.host)
        }
        None => false,
    }
}

fn scheme_of(url: &str) -> Option<String> {
    url.split_once(':').map(|(s, _)| s.to_ascii_lowercase())
}

/// True if the WebView may navigate here, including about/file/data.
pub fn can_load(url: &str) -> bool {
    if let Some(scheme) = scheme_of(url) {
        if matches!(scheme.as_str(), "file" | "about" | "data" | "javascript") {
            return true;
        }
    }
    is_allowed_url(Some(url)) || is_traffic_challenge(Some(url))
}

pub fn is_traffic_challenge(url: Option<&str>) -> bool {
    let Some(url) = url else { return false };
    let Some(parsed) = parse_url(url) else { return false };
    let host = parsed.host.to_ascii_lowercase();
    parsed.scheme == "https"
        && !parsed.has_userinfo
        && port_ok(parsed.port)
        && (host == "google.com" || host == "www.google.com" || is_youtube_host(&host))
        && (parsed.path == "/sorry" || parsed.path.starts_with("/sorry/"))
}

pub fn is_login_url(url: Option<&str>) -> bool {
    if !is_allowed_url(url) {
        return false;
    }
    let Some(parsed) = url.and_then(parse_url) else { return false };
    let host = parsed.host.to_ascii_lowercase();
    if is_login_host(&host) {
        return true;
    }
    if !is_youtube_host(&host) {
        return false;
    }
    let path = parsed.path.to_ascii_lowercase();
    path == "/signin"
        || path.starts_with("/signin/")
        || path.starts_with("/accounts/")
        || path == "/activate"
        || path == "/check_connection"
        || path == "/set_setting"
}

pub fn is_verification_return(url: Option<&str>) -> bool {
    if !is_allowed_url(url) || is_traffic_challenge(url) || is_login_url(url) {
        return false;
    }
    let Some(parsed) = url.and_then(parse_url) else { return false };
    let host = parsed.host.to_ascii_lowercase();
    is_youtube_host(&host)
        && host != "accounts.youtube.com"
        && host != "consent.youtube.com"
}

pub fn should_inject(url: Option<&str>) -> bool {
    if !is_allowed_url(url) || is_login_url(url) || is_traffic_challenge(url) {
        return false;
    }
    let Some(parsed) = url.and_then(parse_url) else { return false };
    let host = parsed.host.to_ascii_lowercase();
    (is_youtube_host(&host) || host == "youtu.be") && host != "accounts.youtube.com"
}

/// Thumbnail-host allowlist of `YoutubeThumbnail.isAllowed`: an exact host
/// set (not suffixes), https only, no userinfo, default port only.
pub fn thumbnail_host_allowed(url: &str) -> bool {
    const THUMBNAIL_HOSTS: [&str; 7] = [
        "i.ytimg.com",
        "i9.ytimg.com",
        "yt3.ggpht.com",
        "yt4.ggpht.com",
        "yt3.googleusercontent.com",
        "lh3.googleusercontent.com",
        "dearrow-thumb.ajay.app",
    ];
    let Some(parsed) = parse_url(url) else {
        return false;
    };
    let host = parsed.host.to_ascii_lowercase();
    parsed.scheme.eq_ignore_ascii_case("https")
        && !parsed.has_userinfo
        && matches!(parsed.port, None | Some(443))
        && THUMBNAIL_HOSTS.contains(&host.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_https_allowlisted_hosts() {
        assert!(is_allowed_url(Some("https://www.youtube.com/watch?v=x")));
        assert!(is_allowed_url(Some("https://m.youtube.com/")));
        assert!(is_allowed_url(Some("https://youtu.be/dQw4w9WgXcQ")));
        assert!(is_allowed_url(Some("https://i.ytimg.com/vi/x/hqdefault.jpg")));
        assert!(is_allowed_url(Some("https://rr1---sn.googlevideo.com/videoplayback")));
        assert!(is_allowed_url(Some("HTTPS://WWW.YOUTUBE.COM/")));
        assert!(is_allowed_url(Some("https://youtube.com:443/watch")));
    }

    #[test]
    fn rejects_bad_urls() {
        assert!(!is_allowed_url(None));
        assert!(!is_allowed_url(Some("")));
        assert!(!is_allowed_url(Some("   ")));
        assert!(!is_allowed_url(Some("http://www.youtube.com/")));
        assert!(!is_allowed_url(Some("https://evil-youtube.com/")));
        assert!(!is_allowed_url(Some("https://youtube.com.evil.com/")));
        assert!(!is_allowed_url(Some("https://user@youtube.com/")));
        assert!(!is_allowed_url(Some("https://youtube.com:8443/")));
        assert!(!is_allowed_url(Some("https://youtube.com:notaport/")));
        assert!(!is_allowed_url(Some("not a url")));
        assert!(!is_allowed_url(Some("https:///watch")));
        assert!(!is_allowed_url(Some("https://[::1")));
    }

    #[test]
    fn can_load_special_schemes() {
        assert!(can_load("about:blank"));
        assert!(can_load("data:text/html,hi"));
        assert!(can_load("file:///sdcard/x"));
        assert!(can_load("javascript:alert(1)"));
        assert!(can_load("https://www.youtube.com/"));
        assert!(can_load("https://www.google.com/sorry/index"));
        assert!(!can_load("https://evil.example/"));
        assert!(!can_load("intent://x"));
    }

    #[test]
    fn traffic_challenge_paths() {
        assert!(is_traffic_challenge(Some("https://www.google.com/sorry")));
        assert!(is_traffic_challenge(Some("https://www.youtube.com/sorry/x?u=1")));
        assert!(!is_traffic_challenge(Some("https://www.google.com/search")));
        assert!(!is_traffic_challenge(Some("http://www.google.com/sorry")));
        assert!(!is_traffic_challenge(None));
    }

    #[test]
    fn login_urls() {
        assert!(is_login_url(Some("https://accounts.google.com/")));
        assert!(is_login_url(Some("https://accounts.google.co.uk/")));
        assert!(is_login_url(Some("https://accounts.youtube.com/")));
        assert!(is_login_url(Some("https://www.youtube.com/signin")));
        assert!(is_login_url(Some("https://m.youtube.com/accounts/")));
        assert!(!is_login_url(Some("https://accounts.google.zz/")));
        assert!(!is_login_url(Some("https://www.youtube.com/watch?v=x")));
        assert!(!is_login_url(Some("https://evil.example/signin")));
    }

    #[test]
    fn login_host_lookalikes_rejected() {
        assert!(!is_allowed_url(Some("https://accounts.google.co.zz/")));
        assert!(is_login_host("accounts.google.com"));
        assert!(!is_login_host("accounts.google.co.zz"));
        assert!(is_login_host("accounts.google"));
    }

    #[test]
    fn verification_return_and_inject() {
        assert!(is_verification_return(Some("https://www.youtube.com/")));
        assert!(!is_verification_return(Some("https://consent.youtube.com/")));
        assert!(!is_verification_return(Some("https://www.google.com/sorry")));
        assert!(should_inject(Some("https://youtu.be/abc")));
        assert!(should_inject(Some("https://m.youtube.com/watch")));
        assert!(!should_inject(Some("https://accounts.google.com/")));
        assert!(!should_inject(Some("https://i.ytimg.com/vi/x")));
    }

    #[test]
    fn parse_ipv6_and_userinfo() {
        let parsed = parse_url("https://[::1]:443/x").unwrap();
        assert_eq!(parsed.host, "::1");
        assert_eq!(parsed.port, Some(443));
        let parsed = parse_url("https://user:pass@youtube.com:443/p?q#f").unwrap();
        assert!(parsed.has_userinfo);
        assert_eq!(parsed.host, "youtube.com");
        assert_eq!(parsed.path, "/p");
        assert!(parse_url("https://youtube.com:bad/").is_none());
        assert!(parse_url("1https://youtube.com/").is_none());
    }

    #[test]
    fn thumbnail_host_allowlist() {
        assert!(thumbnail_host_allowed("https://i.ytimg.com/vi/x/hqdefault.jpg"));
        assert!(thumbnail_host_allowed("https://yt3.ggpht.com/a.jpg"));
        assert!(thumbnail_host_allowed("https://dearrow-thumb.ajay.app/api/x"));
        assert!(thumbnail_host_allowed("https://I.YTIMG.COM/vi/x.jpg"));
        assert!(!thumbnail_host_allowed("http://i.ytimg.com/vi/x.jpg"));
        assert!(!thumbnail_host_allowed("https://i9.ytimg.com.evil.com/x.jpg"));
        assert!(!thumbnail_host_allowed("https://evil-ytimg.com/x.jpg"));
        assert!(!thumbnail_host_allowed("https://i.ytimg.com:8443/x.jpg"));
        assert!(!thumbnail_host_allowed("https://user@i.ytimg.com/x.jpg"));
        assert!(!thumbnail_host_allowed("not a url"));
    }
}

