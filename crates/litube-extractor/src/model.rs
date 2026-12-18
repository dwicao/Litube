//! Serializable stream models. Port of the fields Litube's logic reads from
//! `com.hhst.youtubelite.extractor.Models` (the Kotlin classes carry many
//! more serialization-only fields; `has_request_plan` stands in for the
//! transient `requestPlan != null` checks).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Format {
    pub url: String,
    pub height: i32,
    pub width: i32,
    pub bitrate: i32,
    pub fps: i32,
    pub quality_label: Option<String>,
    pub codec: Option<String>,
    /// e.g. `WEBM` or `MPEG_4`.
    pub container: Option<String>,
    pub itag: Option<i32>,
    pub video_only: bool,
    pub audio_only: bool,
    /// e.g. `video/mp4`, `audio/webm`.
    pub mime_type: String,
    pub init_start: i32,
    pub init_end: i32,
    pub index_start: i32,
    pub index_end: i32,
    pub approx_duration_ms: i64,
    pub sample_rate: i32,
    pub audio_channels: i32,
    pub audio_locale: Option<String>,
    pub audio_track_id: Option<String>,
    pub audio_track_name: Option<String>,
    /// `original`, `dubbed`, `descriptive`, or `secondary`.
    pub audio_track_type: Option<String>,
    pub audio_track_original: bool,
    pub format_key: Option<String>,
    pub resource_identity: Option<String>,
    pub expires_at_millis: Option<i64>,
    /// True when the format carries a media request plan (transient upstream).
    pub has_request_plan: bool,
}

impl Format {
    pub fn new(url: &str) -> Self {
        Self { url: url.to_string(), init_start: -1, init_end: -1, index_start: -1, index_end: -1, approx_duration_ms: -1, sample_rate: -1, audio_channels: -1, ..Self::default() }
    }

    /// Usable sidx range for synthetic DASH. `>= 0` alone would accept a
    /// missing range and emit a broken `indexRange="0-0"`.
    pub fn has_dash_ranges(&self) -> bool {
        self.init_start >= 0 && self.init_end >= self.init_start && self.index_end > self.index_start
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subtitle {
    pub url: String,
    pub language_code: String,
    pub auto_generated: bool,
    pub mime_type: String,
    pub has_request_plan: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metadata {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    /// Length in seconds.
    pub duration: i64,
    pub thumbnail_url: Option<String>,
    pub is_live: bool,
}

impl Metadata {
    pub fn copy_from(&mut self, other: &Metadata) {
        self.id = other.id.clone();
        self.title = other.title.clone();
        self.author = other.author.clone();
        self.description = other.description.clone();
        self.duration = other.duration;
        self.thumbnail_url = other.thumbnail_url.clone();
        self.is_live = other.is_live;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_ranges_require_valid_index() {
        let mut f = Format::new("https://x");
        assert!(!f.has_dash_ranges());
        f.init_start = 0;
        f.init_end = 100;
        f.index_start = 100;
        f.index_end = 200;
        assert!(f.has_dash_ranges());
        f.index_end = 100;
        assert!(!f.has_dash_ranges());
        f.index_start = 200;
        f.index_end = 100;
        assert!(!f.has_dash_ranges());
    }

    #[test]
    fn metadata_copy_from() {
        let mut target = Metadata::default();
        let source = Metadata {
            id: "abc".to_string(),
            title: "Title".to_string(),
            author: Some("Author".to_string()),
            description: None,
            duration: 42,
            thumbnail_url: Some("https://i.ytimg.com/vi/abc".to_string()),
            is_live: true,
        };
        target.copy_from(&source);
        assert_eq!(target, source);
    }

    #[test]
    fn subtitle_defaults() {
        let s = Subtitle::default();
        assert_eq!(s.language_code, "");
        assert!(!s.auto_generated);
        assert!(!s.has_request_plan);
    }
}
