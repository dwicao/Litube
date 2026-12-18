//! Port of `ui/about/StableVersion.kt`.

/// Development builds keep their own channel: any dev/alpha/beta/rc/snapshot
/// marker (case-insensitive substring) marks a development build.
pub fn is_development(version: &str) -> bool {
    let lower = version.to_ascii_lowercase();
    ["dev", "alpha", "beta", "rc", "snapshot"].iter().any(|marker| lower.contains(marker))
}

fn numbers(value: &str) -> Option<[i64; 3]> {
    let text = value.strip_prefix('v').unwrap_or(value);
    let mut split = text.split('.');
    let major: i64 = split.next()?.parse().ok()?;
    let minor: i64 = split.next()?.parse().ok()?;
    let patch: i64 = match split.next() {
        Some(segment) => {
            // The Kotlin regex only captures a trailing digits-only segment;
            // parse() rejects anything else, mirroring toIntOrNull() ?: 0 on
            // the matched group is close enough for the numeric prefix.
            segment.parse().unwrap_or(0)
        }
        None => 0,
    };
    Some([major, minor, patch])
}

/// Stable releases compare numeric components; the first differing
/// component decides, equal versions are never "newer".
pub fn is_newer(current: &str, latest: &str) -> bool {
    let (Some(old), Some(next)) = (numbers(current), numbers(latest)) else { return false };
    for (candidate, existing) in next.iter().zip(old.iter()) {
        if candidate != existing {
            return candidate > existing;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn development_markers() {
        assert!(is_development("5.0.0-dev"));
        assert!(is_development("5.0.0-alpha.1"));
        assert!(is_development("5.0.0-BETA"));
        assert!(is_development("5.0.0-rc2"));
        assert!(is_development("5.0.0-SNAPSHOT"));
        assert!(!is_development("5.0.0"));
        assert!(!is_development("v5.0.0"));
    }

    #[test]
    fn newer_compares_numeric_components() {
        assert!(is_newer("4.0.1", "5.0.0"));
        assert!(is_newer("5.0.0", "5.0.1"));
        assert!(is_newer("5.0", "5.0.1"));
        assert!(is_newer("v4.9.9", "5.0.0"));
        assert!(!is_newer("5.0.0", "5.0.0"));
        assert!(!is_newer("5.1.0", "5.0.9"));
        assert!(!is_newer("dev-build", "5.0.0"));
        assert!(!is_newer("5.0.0", "dev-build"));
        assert!(!is_newer("5", "6"));
    }
}
