//! Synthetic DASH MPD building from formats' byte-range info: wrapping
//! adaptive range streams in DASH lets ExoPlayer use its DASH pipeline
//! (adaptive buffering, SegmentBase index seek) without a remote manifest.
//! A video pool becomes one manifest with a representation per format so
//! quality switching is a track selection, not a media-source rebuild.
//! Port of `player/datasource/DashManifestFactory.kt`; `None` replaces the
//! Kotlin `require(...)` failures (missing ranges/duration, empty pool).

use litube_core::markup;
use litube_extractor::model::Format;

fn resolve_duration(formats: &[Format], duration_ms_fallback: i64) -> Option<i64> {
    if let Some(format) = formats.iter().find(|f| f.approx_duration_ms > 0) {
        return Some(format.approx_duration_ms);
    }
    if duration_ms_fallback > 0 {
        Some(duration_ms_fallback)
    } else {
        None
    }
}

fn format_duration(ms: i64) -> String {
    let whole_sec = ms / 1000;
    let frac = ms % 1000;
    if frac == 0 {
        whole_sec.to_string()
    } else {
        format!("{whole_sec}.{:03}", frac.abs())
    }
}

fn append_header(out: &mut String, duration_ms: i64) {
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    out.push_str("<MPD xmlns=\"urn:mpeg:DASH:schema:MPD:2011\"");
    out.push_str(" minBufferTime=\"PT1.500S\"");
    out.push_str(" profiles=\"urn:mpeg:dash:profile:full:2011\"");
    out.push_str(" type=\"static\"");
    out.push_str(&format!(
        " mediaPresentationDuration=\"PT{}S\"",
        format_duration(duration_ms)
    ));
    out.push('>');
}

fn guess_mime_type(format: &Format) -> &'static str {
    match (format.audio_only, format.container.as_deref()) {
        (true, Some("M4A")) | (true, Some("MP4")) => "audio/mp4",
        (true, Some("WEBMA")) | (true, Some("WEBM")) => "audio/webm",
        (true, _) => "audio/mp4",
        (false, Some("WEBM")) => "video/webm",
        (false, _) => "video/mp4",
    }
}

// Per-rendition codec params in mimeType must stay off the AdaptationSet:
// keeping them there splits each profile/level into a fixed single track.
// Codecs already belong on each Representation; group by container MIME alone.
fn container_mime_type(format: &Format) -> String {
    let base = format
        .mime_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if base.is_empty() {
        guess_mime_type(format).to_string()
    } else {
        base
    }
}

/// Conservative per-height bandwidth floors when the extractor could not
/// report a bitrate: a missing bandwidth breaks some DASH parsers, and an
/// order-of-magnitude floor is enough for the player to distinguish the
/// representations it must not start with.
fn fallback_bandwidth(format: &Format) -> i32 {
    if format.audio_only {
        return 128_000;
    }
    match format.height {
        h if h >= 2160 => 15_000_000,
        h if h >= 1440 => 8_000_000,
        h if h >= 1080 => 4_000_000,
        h if h >= 720 => 2_000_000,
        h if h >= 480 => 1_000_000,
        h if h >= 360 => 600_000,
        _ => 400_000,
    }
}

fn append_representation(out: &mut String, format: &Format, fallback_id: i32) {
    let codecs = markup::xml(format.codec.as_deref().unwrap_or(""));
    let bandwidth = if format.bitrate > 0 {
        format.bitrate
    } else {
        fallback_bandwidth(format)
    };
    out.push_str(&format!(
        "<Representation id=\"{}\" bandwidth=\"{bandwidth}\"",
        format.itag.unwrap_or(fallback_id)
    ));
    if !codecs.trim().is_empty() {
        out.push_str(&format!(" codecs=\"{codecs}\""));
    }
    if format.width > 0 {
        out.push_str(&format!(" width=\"{}\"", format.width));
    }
    if format.height > 0 {
        out.push_str(&format!(" height=\"{}\"", format.height));
    }
    if format.fps > 0 {
        out.push_str(&format!(" frameRate=\"{}\"", format.fps));
    }
    if format.audio_only && format.sample_rate > 0 {
        out.push_str(&format!(" audioSamplingRate=\"{}\"", format.sample_rate));
    }
    out.push('>');
    if format.audio_only && format.audio_trans_channels_present() {
        out.push_str(&format!(
            "<AudioChannelConfiguration schemeIdUri=\"urn:mpeg:dash:23003:3:audio_channel_configuration:2012\" value=\"{}\"/>",
            format.audio_channels
        ));
    }
    out.push_str(&format!("<BaseURL>{}</BaseURL>", markup::xml(&format.url)));
    out.push_str(&format!(
        "<SegmentBase indexRange=\"{}-{}\">",
        format.index_start, format.index_end
    ));
    out.push_str(&format!(
        "<Initialization range=\"{}-{}\"/>",
        format.init_start, format.init_end
    ));
    out.push_str("</SegmentBase></Representation>");
}

trait AudioChannelsPresent {
    fn audio_trans_channels_present(&self) -> bool;
}

impl AudioChannelsPresent for Format {
    fn audio_trans_channels_present(&self) -> bool {
        self.audio_channels > 0
    }
}

fn append_adaptation_set(out: &mut String, set_id: usize, group: &[&Format], fallback_base: i32) {
    let first = group[0];
    out.push_str(&format!(
        "<AdaptationSet id=\"{set_id}\" mimeType=\"{}\" subsegmentAlignment=\"true\"",
        markup::xml(&container_mime_type(first))
    ));
    if first.audio_only {
        if let Some(locale) = &first.audio_locale {
            out.push_str(&format!(" lang=\"{}\"", markup::xml(locale)));
        }
    }
    out.push('>');
    for (index, format) in group.iter().enumerate() {
        append_representation(out, format, fallback_base + index as i32);
    }
    out.push_str("</AdaptationSet>");
}

/// One-format manifest. None when the format lacks DASH ranges or duration.
pub fn build(format: &Format, duration_ms_fallback: i64) -> Option<String> {
    if !format.has_dash_ranges() {
        return None;
    }
    let duration_ms = resolve_duration(std::slice::from_ref(format), duration_ms_fallback)?;
    let mut out = String::new();
    append_header(&mut out, duration_ms);
    out.push_str("<Period>");
    append_adaptation_set(&mut out, 0, &[format], 0);
    out.push_str("</Period></MPD>");
    Some(out)
}

/// Groups one AdaptationSet per MIME type: the player adapts bitrate only
/// within an AdaptationSet, so mp4 and webm representations must not share
/// one. None when the pool is empty, lacks ranges, or has no duration.
pub fn build_pool(formats: &[Format], duration_ms_fallback: i64) -> Option<String> {
    if formats.is_empty() || formats.iter().any(|f| !f.has_dash_ranges()) {
        return None;
    }
    let duration_ms = resolve_duration(formats, duration_ms_fallback)?;
    let mut out = String::new();
    append_header(&mut out, duration_ms);
    out.push_str("<Period>");
    // First-encounter group order, matching Kotlin's groupBy.
    let mut groups: Vec<(String, Vec<&Format>)> = Vec::new();
    for format in formats {
        let mime = container_mime_type(format);
        match groups.iter_mut().find(|(existing, _)| *existing == mime) {
            Some((_, group)) => group.push(format),
            None => groups.push((mime, vec![format])),
        }
    }
    let mut next_fallback_id: i32 = 0;
    for (set_id, (_, group)) in groups.iter().enumerate() {
        append_adaptation_set(&mut out, set_id, group, next_fallback_id);
        next_fallback_id += group.len() as i32;
    }
    out.push_str("</Period></MPD>");
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video_format(itag: i32, height: i32, mime: &str) -> Format {
        Format {
            url: format!("https://example.com/v{itag}.mp4"),
            itag: Some(itag),
            height,
            width: height * 16 / 9,
            bitrate: height * 4_000,
            fps: 30,
            codec: Some("avc1.640028".to_string()),
            container: Some("MP4".to_string()),
            mime_type: mime.to_string(),
            init_start: 0,
            init_end: 740,
            index_start: 741,
            index_end: 1256,
            approx_duration_ms: 123_456,
            ..Format::new("")
        }
    }

    #[test]
    fn build_valid_format_contains_required_elements() {
        let mut format = video_format(137, 1080, "video/mp4");
        format.url = "https://example.com/video.mp4".to_string();
        format.width = 1920;
        format.bitrate = 5_000_000;
        let mpd = build(&format, -1).unwrap();
        assert!(mpd.contains("<MPD"));
        assert!(mpd.contains("mediaPresentationDuration=\"PT123.456S\""));
        assert!(mpd.contains("<AdaptationSet id=\"0\" mimeType=\"video/mp4\""));
        assert!(mpd.contains("indexRange=\"741-1256\""));
        assert!(mpd.contains("<Initialization range=\"0-740\"/>"));
        assert!(mpd.contains("<BaseURL>https://example.com/video.mp4</BaseURL>"));
    }

    #[test]
    fn build_unknown_video_bitrate_uses_height_estimate() {
        let mut format = video_format(137, 1080, "video/mp4");
        format.bitrate = 0;
        format.approx_duration_ms = 1_000;
        let mpd = build(&format, -1).unwrap();
        assert!(mpd.contains("bandwidth=\"4000000\""));
    }

    #[test]
    fn build_escapes_url_ampersands() {
        let mut format = video_format(137, 1080, "video/mp4");
        format.url = "https://example.com/video.mp4?a=1&b=2".to_string();
        format.bitrate = 1_000;
        let mpd = build(&format, -1).unwrap();
        assert!(mpd.contains("<BaseURL>https://example.com/video.mp4?a=1&amp;b=2</BaseURL>"));
        assert!(!mpd.contains("?a=1&b=2"));
    }

    #[test]
    fn build_audio_format_includes_audio_config() {
        let format = Format {
            url: "https://example.com/audio.m4a".to_string(),
            itag: Some(140),
            bitrate: 128_000,
            codec: Some("mp4a.40.2".to_string()),
            container: Some("M4A".to_string()),
            mime_type: "audio/mp4".to_string(),
            init_start: 0,
            init_end: 600,
            index_start: 601,
            index_end: 1200,
            approx_duration_ms: 60_000,
            audio_only: true,
            audio_channels: 2,
            sample_rate: 44100,
            ..Format::new("")
        };
        let mpd = build(&format, -1).unwrap();
        assert!(mpd.contains("mimeType=\"audio/mp4\""));
        assert!(mpd.contains("audioSamplingRate=\"44100\""));
        assert!(mpd.contains("AudioChannelConfiguration"));
        assert!(
            mpd.find("AudioChannelConfiguration").unwrap()
                < mpd.find("SegmentBase").unwrap()
        );
    }

    #[test]
    fn build_missing_ranges_returns_none() {
        let format = Format::new("https://example.com/video.mp4");
        assert!(build(&format, -1).is_none());
    }

    #[test]
    fn build_fallback_duration_used_when_approx_unknown() {
        let mut format = video_format(137, 1080, "video/mp4");
        format.approx_duration_ms = -1;
        let mpd = build(&format, 30_000).unwrap();
        assert!(mpd.contains("mediaPresentationDuration=\"PT30S\""));
    }

    #[test]
    fn build_pool_groups_representations_per_mime() {
        let formats = vec![
            video_format(137, 1080, "video/mp4"),
            video_format(136, 720, "video/mp4"),
            video_format(247, 720, "video/webm"),
        ];
        let mpd = build_pool(&formats, -1).unwrap();
        assert!(mpd.contains("<AdaptationSet id=\"0\" mimeType=\"video/mp4\""));
        assert!(mpd.contains("<AdaptationSet id=\"1\" mimeType=\"video/webm\""));
        assert!(mpd.contains("<Representation id=\"137\""));
        assert!(mpd.contains("<Representation id=\"136\""));
        assert!(mpd.contains("<Representation id=\"247\""));
        assert!(mpd.contains("height=\"1080\""));
        assert!(mpd.contains("height=\"720\""));
    }

    #[test]
    fn codec_parameters_do_not_split_adaptive_resolutions() {
        let mut second = video_format(136, 720, "video/mp4; codecs=\"avc1.4d401f\"");
        second.codec = Some("avc1.4d401f".to_string());
        let formats = vec![
            video_format(137, 1080, "video/mp4; codecs=\"avc1.640028\""),
            second,
        ];
        let mpd = build_pool(&formats, -1).unwrap();
        assert_eq!(mpd.matches("<AdaptationSet ").count(), 1);
        assert!(mpd.contains("mimeType=\"video/mp4\""));
        assert!(mpd.contains("codecs=\"avc1.640028\""));
        assert!(mpd.contains("codecs=\"avc1.4d401f\""));
    }

    #[test]
    fn build_pool_empty_or_rangeless_returns_none() {
        assert!(build_pool(&[], -1).is_none());
        let rangeless = Format::new("https://example.com/v.mp4");
        assert!(build_pool(&[rangeless], -1).is_none());
    }

    #[test]
    fn build_pool_null_itag_falls_back_to_unique_ids() {
        let mut first = video_format(137, 1080, "video/mp4");
        first.itag = None;
        let mut second = video_format(136, 720, "video/mp4");
        second.itag = None;
        let mpd = build_pool(&[first, second], -1).unwrap();
        assert!(mpd.contains("<Representation id=\"0\""));
        assert!(mpd.contains("<Representation id=\"1\""));
    }
}
