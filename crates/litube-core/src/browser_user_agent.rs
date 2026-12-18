//! WebView-to-browser User-Agent shaping.
//! Port of `core/BrowserUserAgent.kt`.

pub fn from_browser(default: &str) -> String {
    let without_webview = default.replace("; wv", "");
    let without_version_token = strip_version_token(&without_webview);
    if without_version_token.contains("Chrome/") && !without_version_token.contains("Mobile") {
        without_version_token.replace(" Safari/", " Mobile Safari/")
    } else {
        without_version_token
    }
}

/// Remove ` Version/<version>` tokens (whitespace + `Version/` + digits/dots),
/// mirroring the Kotlin regex `\s+Version/[0-9.]+`.
fn strip_version_token(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() && value[i..].starts_with(" Version/") {
            let mut j = i + " Version/".len();
            let digits_start = j;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            if j > digits_start {
                i = j;
                continue;
            }
        }
        let next = value[i..].chars().next().unwrap();
        out.push(next);
        i += next.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_webview_and_version_tokens() {
        let ua = "Mozilla/5.0 (Linux; Android 13; Pixel 7; wv) AppleWebKit/537.36 Version/4.0 Chrome/120.0 Mobile Safari/537.36";
        let result = from_browser(ua);
        assert!(!result.contains("; wv"));
        assert!(!result.contains("Version/"));
        assert!(result.contains("Mobile Safari/537.36"));
    }

    #[test]
    fn adds_mobile_for_desktop_chrome() {
        let ua = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120.0 Safari/537.36";
        assert_eq!(
            from_browser(ua),
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120.0 Mobile Safari/537.36"
        );
    }

    #[test]
    fn leaves_other_agents_alone() {
        assert_eq!(from_browser("PlainAgent/1.0"), "PlainAgent/1.0");
        assert_eq!(from_browser(""), "");
    }
}
