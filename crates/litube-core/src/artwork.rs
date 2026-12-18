//! Artwork source selection. Port of `core/ArtworkSources.kt`.

use crate::url_policy::parse_url;

const COVER_QUALITIES: [&str; 6] = [
    "default",
    "mqdefault",
    "hqdefault",
    "sddefault",
    "hq720",
    "maxresdefault",
];

/// Nearby card sizes share a decoded image, including during window resizing.
pub fn decode_dimension(target_px: i32) -> i32 {
    (((target_px.clamp(64, 1600) + 63) / 64) * 64).min(1600)
}

struct CoverPath<'a> {
    directory: &'a str,
    video_id: &'a str,
    quality: &'a str,
}

fn parse_cover_path(path: &str) -> Option<CoverPath<'_>> {
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    let directory = segments.next()?;
    if directory != "vi" && directory != "vi_webp" {
        return None;
    }
    let video_id = segments.next()?;
    if video_id.len() != 11
        || !video_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    let file = segments.next()?;
    if segments.next().is_some() {
        return None;
    }
    let (quality, extension) = file.rsplit_once('.')?;
    if !COVER_QUALITIES.contains(&quality) {
        return None;
    }
    if directory == "vi_webp" && extension != "webp" {
        return None;
    }
    if directory == "vi" && extension != "jpg" {
        return None;
    }
    Some(CoverPath { directory, video_id, quality })
}

pub fn sources(url: Option<&str>, target_px: i32) -> Vec<String> {
    let Some(url) = url else { return Vec::new() };
    if url.trim().is_empty() {
        return Vec::new();
    }
    if target_px <= 320 {
        return vec![url.to_string()];
    }
    let Some(parsed) = parse_url(url) else { return vec![url.to_string()] };
    let host_ok = parsed.host == "i.ytimg.com" || parsed.host == "i9.ytimg.com";
    if parsed.scheme != "https"
        || !host_ok
        || parsed.has_userinfo
        || !matches!(parsed.port, None | Some(443))
    {
        return vec![url.to_string()];
    }
    let Some(cover) = parse_cover_path(&parsed.path) else { return vec![url.to_string()] };
    if matches!(cover.quality, "hq720" | "maxresdefault") && !parsed.has_query {
        return vec![url.to_string()];
    }
    let extension = if cover.directory == "vi_webp" { "webp" } else { "jpg" };
    let preferred = format!(
        "https://{}/{}/{}/hq720.{}",
        parsed.host, cover.directory, cover.video_id, extension
    );
    let mut out = vec![preferred];
    if !out.contains(&url.to_string()) {
        out.push(url.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimension_rounds_up_to_64_grid() {
        assert_eq!(decode_dimension(0), 64);
        assert_eq!(decode_dimension(64), 64);
        assert_eq!(decode_dimension(65), 128);
        assert_eq!(decode_dimension(320), 320);
        assert_eq!(decode_dimension(1600), 1600);
        assert_eq!(decode_dimension(4000), 1600);
    }

    #[test]
    fn small_targets_and_blank_short_circuit() {
        assert!(sources(None, 800).is_empty());
        assert!(sources(Some(""), 800).is_empty());
        let url = "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg";
        assert_eq!(sources(Some(url), 320), vec![url.to_string()]);
    }

    #[test]
    fn upgrades_cover_to_hq720() {
        let url = "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg";
        let upgraded = sources(Some(url), 800);
        assert_eq!(upgraded[0], "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg");
        assert_eq!(upgraded[1], url);
        let webp = "https://i9.ytimg.com/vi_webp/dQw4w9WgXcQ/mqdefault.webp";
        assert_eq!(
            sources(Some(webp), 800)[0],
            "https://i9.ytimg.com/vi_webp/dQw4w9WgXcQ/hq720.webp"
        );
    }

    #[test]
    fn non_cover_urls_unchanged() {
        for url in [
            "https://example.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
            "http://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg",
            "https://i.ytimg.com/vi/short/hqdefault.jpg",
            "https://i.ytimg.com/other/path.jpg",
            "not a url",
        ] {
            assert_eq!(sources(Some(url), 800), vec![url.to_string()], "{url}");
        }
        // hq720 with a query is still upgraded-shaped but returned as-is only
        // without one; with a query the preferred (query-less) form leads.
        let with_query = "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg?sqp=x";
        let result = sources(Some(with_query), 800);
        assert_eq!(result[0], "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg");
    }
}
