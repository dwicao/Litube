//! Video/audio format selection. Port of
//! `com.hhst.youtubelite.player.datasource.StreamSelection`.

use crate::audio_track;
use litube_extractor::model::Format;

/// Nearest lower height to the preference, then smallest step up;
/// null/invalid selects the highest.
pub fn select_video<'a>(formats: &'a [Format], preferred_quality: Option<&str>) -> Option<&'a Format> {
    let best = filter_best(formats);
    select_video_quality(&best, preferred_quality, |f| f.height, |f| f.fps)
        .copied()
        .or_else(|| best.first().copied())
}

pub fn select_video_quality<'a, T>(
    candidates: &'a [T],
    preferred_quality: Option<&str>,
    height: impl Fn(&T) -> i32,
    fps: impl Fn(&T) -> i32,
) -> Option<&'a T> {
    let mut sorted: Vec<&T> = candidates.iter().filter(|c| height(c) > 0).collect();
    sorted.sort_by(|a, b| height(b).cmp(&height(a)).then_with(|| fps(b).cmp(&fps(a))));
    let target = preferred_quality.map(parse_height).unwrap_or(0);
    if target <= 0 {
        return sorted.first().copied();
    }
    let chosen_height = match sorted.iter().find(|c| height(c) <= target) {
        Some(first) => height(first),
        None => match sorted.last() {
            Some(last) => height(last),
            None => return None,
        },
    };
    let target_fps = preferred_quality.map(parse_fps).unwrap_or(0);
    sorted
        .iter()
        .copied()
        .filter(|c| height(c) == chosen_height)
        .find(|c| target_fps > 0 && fps(c) == target_fps)
        .or_else(|| sorted.iter().copied().find(|c| height(c) == chosen_height))
}

pub fn audio_candidates<'a>(formats: &'a [Format], preferred_key: Option<&str>) -> Vec<&'a Format> {
    let matching: Vec<&Format> = match preferred_key {
        None => formats.iter().collect(),
        Some(key) if key.trim().is_empty() => formats.iter().collect(),
        Some(key) => audio_track::matching_formats(formats, key),
    };
    let originals: Vec<&Format> = matching.iter().copied().filter(|f| audio_track::is_original(f)).collect();
    if !originals.is_empty() {
        return originals;
    }
    let defaults: Vec<&Format> = matching
        .iter()
        .copied()
        .filter(|f| f.audio_track_type.as_deref().map_or(false, |t| t.eq_ignore_ascii_case("default")))
        .collect();
    if !defaults.is_empty() {
        return defaults;
    }
    matching
}

pub fn select_audio<'a>(formats: &'a [Format], preferred_key: Option<&str>) -> Option<&'a Format> {
    let mut best: Option<&Format> = None;
    for candidate in audio_candidates(formats, preferred_key) {
        if best.map_or(true, |current| candidate.bitrate > current.bitrate) {
            best = Some(candidate);
        }
    }
    best
}

pub fn filter_best(formats: &[Format]) -> Vec<&Format> {
    let mut best: Vec<&Format> = Vec::new();
    for format in formats {
        match best.iter().position(|f| f.height == format.height && f.fps == format.fps) {
            Some(index) => {
                if is_better(format, best[index]) {
                    best[index] = format;
                }
            }
            None => best.push(format),
        }
    }
    best.sort_by(|a, b| b.height.cmp(&a.height).then_with(|| b.fps.cmp(&a.fps)));
    best
}

pub fn is_better(a: &Format, b: &Format) -> bool {
    if !a.has_request_plan && !b.has_request_plan {
        let pot_a = has_po_token(a);
        let pot_b = has_po_token(b);
        if pot_a != pot_b {
            return pot_a;
        }
    }
    let pa = codec_priority(a.codec.as_deref());
    let pb = codec_priority(b.codec.as_deref());
    if pa != pb {
        return pa > pb;
    }
    if a.fps != b.fps {
        return a.fps > b.fps;
    }
    a.bitrate > b.bitrate
}

/// Playback-stable pool: decodable first, poToken first, then anything
/// except ANDROID_VR (pot-less ANDROID_VR 403s mid-stream — last resort
/// only). Empty when nothing is hardware-decodable so the caller fails fast
/// into re-extract instead of handing the player an undecodable stream.
pub fn prefer_playable<'a>(
    formats: &'a [Format],
    is_decodable: impl Fn(&Format) -> bool,
    allow_android_vr: bool,
) -> Vec<&'a Format> {
    let decodable: Vec<&Format> = formats.iter().filter(|f| is_decodable(f)).collect();
    if decodable.iter().any(|f| f.has_request_plan) {
        return decodable.into_iter().filter(|f| f.has_request_plan).collect();
    }
    let with_pot: Vec<&Format> = decodable.iter().copied().filter(|f| has_po_token(f)).collect();
    if !with_pot.is_empty() {
        return with_pot;
    }
    let stable: Vec<&Format> = decodable.iter().copied().filter(|f| !is_android_vr(f)).collect();
    if !stable.is_empty() {
        return stable;
    }
    if allow_android_vr && !decodable.is_empty() {
        return decodable;
    }
    Vec::new()
}

pub fn has_po_token(format: &Format) -> bool {
    format.url.contains("?pot=") || format.url.contains("&pot=")
}

pub fn is_android_vr(format: &Format) -> bool {
    streaming_client(&format.url) == Some("ANDROID_VR")
}

pub fn is_muxed(format: &Format) -> bool {
    !format.video_only && !format.audio_only
}

/// True when the format's minting client serves adaptive URLs without the
/// ~64 s read window pot-less IOS/ANDROID/WEB URLs are throttled by.
pub fn is_window_exempt(format: &Format) -> bool {
    streaming_client(&format.url) == Some("VISIONOS") || has_po_token(format)
}

pub fn streaming_client(url: &str) -> Option<&str> {
    let amp = url.find("&c=");
    let query = url.find("?c=");
    let start = match (amp, query) {
        (Some(a), Some(q)) => {
            if a < q { a + 3 } else { q + 3 }
        }
        (Some(a), None) => a + 3,
        (None, Some(q)) => q + 3,
        (None, None) => return None,
    };
    let end = url[start..].find('&').map_or(url.len(), |rel| start + rel);
    let value = &url[start..end];
    if value.is_empty() { None } else { Some(value) }
}

pub fn codec_priority(codec: Option<&str>) -> i32 {
    let lower = codec.unwrap_or("").to_ascii_lowercase();
    if lower.is_empty() {
        return 0;
    }
    if lower.starts_with("avc") || lower.starts_with("h264") {
        4
    } else if lower.starts_with("vp9") || lower.starts_with("vp09") || lower.contains("vp8") {
        // VP9 arrives as "vp9" or RFC 6381 ("vp09.00.10.08" — no "vp9" substring).
        3
    } else if lower.contains("h265") || lower.contains("hevc") || lower.starts_with("hvc1") || lower.starts_with("hev1") {
        // HEVC arrives as h265/hevc or RFC 6381 ("hev1.1.6.L93").
        2
    } else if lower.contains("av01") || lower.contains("av1") {
        1
    } else {
        0
    }
}

pub fn parse_height(quality: &str) -> i32 {
    if quality.eq_ignore_ascii_case("4K") {
        return 2160;
    }
    if let Some(p_index) = quality.find('p') {
        if p_index > 0 {
            return quality[..p_index].parse::<i32>().unwrap_or(0);
        }
    }
    quality.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<i32>().unwrap_or(0)
}

pub fn parse_fps(quality: &str) -> i32 {
    match quality.find('p') {
        Some(p_index) if p_index + 1 < quality.len() => {
            quality[p_index + 1..].parse::<i32>().unwrap_or(0)
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(height: i32, fps: i32, codec: &str, bitrate: i32) -> Format {
        Format {
            url: format!("https://x/v{height}-{fps}-{codec}"),
            height,
            width: 1920,
            fps,
            bitrate,
            codec: Some(codec.to_string()),
            video_only: true,
            ..Format::new("https://x")
        }
    }

    #[test]
    fn selects_nearest_lower_then_up() {
        let formats = vec![
            video(1080, 30, "avc", 100),
            video(720, 30, "avc", 100),
            video(720, 60, "avc", 100),
            video(360, 30, "avc", 100),
        ];
        assert_eq!(select_video(&formats, Some("720p")).unwrap().fps, 60);
        assert_eq!(select_video(&formats, Some("720p60")).unwrap().fps, 60);
        assert_eq!(select_video(&formats, Some("480p")).unwrap().height, 360);
        assert_eq!(select_video(&formats, Some("4K")).unwrap().height, 1080);
        assert_eq!(select_video(&formats, None).unwrap().height, 1080);
        assert_eq!(select_video(&formats, Some("bogus")).unwrap().height, 1080);
    }

    #[test]
    fn missing_dimensions_fall_back_to_first_best() {
        let mut no_dims = video(0, 0, "avc", 1);
        no_dims.url = "https://x/nodims".to_string();
        let formats = vec![no_dims];
        assert_eq!(select_video(&formats, Some("720p")).unwrap().url, "https://x/nodims");
        assert_eq!(select_video(&[], Some("720p")), None);
    }

    #[test]
    fn filter_best_prefers_pot_and_codec() {
        let mut pot = video(720, 30, "vp9", 100);
        pot.url = "https://x/v?pot=abc".to_string();
        let plain = video(720, 30, "avc", 999);
        let pool = [plain.clone(), pot.clone()];
        let best = filter_best(&pool);
        assert_eq!(best.len(), 1);
        assert!(best[0].url.contains("pot="));
        assert!(is_better(&pot, &plain));
        // With a request plan on one side the poToken branch is skipped and
        // codec priority decides.
        let mut planned = video(720, 30, "vp9", 100);
        planned.has_request_plan = true;
        assert!(!is_better(&planned, &plain));
    }

    #[test]
    fn audio_selection_prefers_original_then_default_then_bitrate() {
        let mut dubbed = Format::new("https://x/dub");
        dubbed.audio_only = true;
        dubbed.bitrate = 300;
        dubbed.audio_track_type = Some("dubbed".to_string());
        dubbed.audio_locale = Some("es".to_string());
        let mut original = Format::new("https://x/orig");
        original.audio_only = true;
        original.bitrate = 100;
        original.audio_track_type = Some("original".to_string());
        original.audio_locale = Some("en".to_string());
        let formats = vec![dubbed.clone(), original.clone()];
        assert_eq!(select_audio(&formats, None).unwrap().url, "https://x/orig");
        assert_eq!(select_audio(&formats, Some("es")).unwrap().url, "https://x/dub");
        assert_eq!(select_audio(&[], None), None);
    }

    #[test]
    fn playable_pool_rules() {
        let mut vr = video(720, 30, "avc", 100);
        vr.url = "https://x/v?c=ANDROID_VR".to_string();
        let normal = video(720, 30, "avc", 100);
        let formats = vec![vr.clone(), normal.clone()];
        let playable = prefer_playable(&formats, |_| true, false);
        assert_eq!(playable.len(), 1);
        assert!(!playable[0].url.contains("ANDROID_VR"));
        let vr_only = vec![vr.clone()];
        assert!(prefer_playable(&vr_only, |_| true, false).is_empty());
        assert_eq!(prefer_playable(&vr_only, |_| true, true).len(), 1);
        assert!(prefer_playable(&formats, |_| false, true).is_empty());
        let mut planned = normal.clone();
        planned.has_request_plan = true;
        let formats = vec![planned.clone(), normal.clone()];
        let playable = prefer_playable(&formats, |_| true, false);
        assert_eq!(playable.len(), 1);
        assert!(playable[0].has_request_plan);
    }

    #[test]
    fn url_and_quality_helpers() {
        let mut f = video(720, 30, "avc", 1);
        f.url = "https://x/v?pot=1&c=VISIONOS".to_string();
        assert!(has_po_token(&f));
        assert!(is_window_exempt(&f));
        assert_eq!(streaming_client(&f.url), Some("VISIONOS"));
        assert_eq!(streaming_client("https://x/v"), None);
        assert_eq!(streaming_client("https://x/v?c="), None);
        assert_eq!(streaming_client("https://x/v?a=1&c=WEB"), Some("WEB"));
        f.url = "https://x/v?c=ANDROID_VR".to_string();
        assert!(is_android_vr(&f));
        assert!(!is_muxed(&f));
        f.video_only = false;
        assert!(is_muxed(&f));
    }

    #[test]
    fn codec_and_quality_parsing() {
        assert_eq!(codec_priority(Some("avc1.640028")), 4);
        assert_eq!(codec_priority(Some("h264")), 4);
        assert_eq!(codec_priority(Some("vp09.00.10.08")), 3);
        assert_eq!(codec_priority(Some("vp8")), 3);
        assert_eq!(codec_priority(Some("hev1.1.6.L93")), 2);
        assert_eq!(codec_priority(Some("h265")), 2);
        assert_eq!(codec_priority(Some("av01.0.05M.08")), 1);
        assert_eq!(codec_priority(Some("mp4a.40.2")), 0);
        assert_eq!(codec_priority(None), 0);
        assert_eq!(parse_height("2160p"), 2160);
        assert_eq!(parse_height("4k"), 2160);
        assert_eq!(parse_height("720"), 720);
        assert_eq!(parse_height("p720"), 720);
        assert_eq!(parse_height(""), 0);
        assert_eq!(parse_fps("720p60"), 60);
        assert_eq!(parse_fps("720p"), 0);
        assert_eq!(parse_fps("720"), 0);
    }
}
