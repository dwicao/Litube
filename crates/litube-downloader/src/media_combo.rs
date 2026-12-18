//! Media3 MP4/M4A combo matrix for the downloader mux path. ENABLED = muxable
//! and proven; GATED = muxer claims support but unproven.
//! Port of `com.hhst.youtubelite.downloader.core.MediaCombo` (mime strings
//! are the Media3 `MimeTypes` values).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboStatus {
    Enabled,
    Gated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub container: &'static str,
    pub video_mime: Option<&'static str>,
    pub audio_mime: Option<&'static str>,
    pub status: ComboStatus,
}

pub const VIDEO_H264: &str = "video/avc";
pub const VIDEO_H265: &str = "video/hevc";
pub const VIDEO_VP9: &str = "video/x-vnd.on.vp9";
pub const VIDEO_AV1: &str = "video/av01";
pub const VIDEO_DOLBY_VISION: &str = "video/dolby-vision";
pub const AUDIO_AAC: &str = "audio/mp4a-latm";
pub const AUDIO_OPUS: &str = "audio/opus";

pub fn matrix(proven_avc_aac: bool, proven_aac_m4a: bool) -> Vec<Entry> {
    vec![
        // Minimum acceptance combo (itag 18 / 137+140).
        Entry {
            container: "MP4",
            video_mime: Some(VIDEO_H264),
            audio_mime: Some(AUDIO_AAC),
            status: if proven_avc_aac { ComboStatus::Enabled } else { ComboStatus::Gated },
        },
        // Audio-only m4a via the MP4 muxer AAC track.
        Entry {
            container: "M4A",
            video_mime: None,
            audio_mime: Some(AUDIO_AAC),
            status: if proven_aac_m4a { ComboStatus::Enabled } else { ComboStatus::Gated },
        },
        Entry { container: "MP4", video_mime: Some(VIDEO_H265), audio_mime: Some(AUDIO_AAC), status: ComboStatus::Gated },
        // VP9 is usually WEBM, not MP4.
        Entry { container: "MP4", video_mime: Some(VIDEO_VP9), audio_mime: Some(AUDIO_AAC), status: ComboStatus::Gated },
        // Playback still hardware-gated.
        Entry { container: "MP4", video_mime: Some(VIDEO_AV1), audio_mime: Some(AUDIO_AAC), status: ComboStatus::Gated },
        // Not an adaptive download target.
        Entry { container: "MP4", video_mime: Some(VIDEO_DOLBY_VISION), audio_mime: Some(AUDIO_AAC), status: ComboStatus::Gated },
        // Opus is typically WEBM audio.
        Entry { container: "MP4", video_mime: Some(VIDEO_H264), audio_mime: Some(AUDIO_OPUS), status: ComboStatus::Gated },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proven_combos_enable() {
        let entries = matrix(true, true);
        assert_eq!(entries.len(), 7);
        assert_eq!(entries[0].status, ComboStatus::Enabled);
        assert_eq!(entries[0].video_mime, Some(VIDEO_H264));
        assert_eq!(entries[1].status, ComboStatus::Enabled);
        assert_eq!(entries[1].container, "M4A");
        assert_eq!(entries[1].video_mime, None);
    }

    #[test]
    fn unproven_combos_gate() {
        let entries = matrix(false, false);
        assert!(entries.iter().all(|e| e.status == ComboStatus::Gated));
        let mixed = matrix(true, false);
        assert_eq!(mixed[0].status, ComboStatus::Enabled);
        assert_eq!(mixed[1].status, ComboStatus::Gated);
    }
}
