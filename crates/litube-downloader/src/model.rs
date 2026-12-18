//! Download task/asset models: the fields the state machine and share
//! parser read. Faithful port of the enums and fingerprint in the Kotlin
//! `DownloadModels`.

/// Pipeline stage. Orthogonal to [`DownloadStatus`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DownloadPhase {
    Resolve,
    Transfer,
    WaitingProcess,
    MergeVerify,
    Save,
    #[default]
    Complete,
}

/// Runtime / interruptible state. Orthogonal to [`DownloadPhase`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DownloadStatus {
    #[default]
    Queued,
    Running,
    Pausing,
    Paused,
    WaitingNetwork,
    WaitingSystem,
    Failed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileAvailability {
    #[default]
    Exists,
    Missing,
    Inaccessible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionKind {
    None,
    Partial,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetKind {
    Video,
    Audio,
    Subtitle,
    Cover,
}

/// The task fields the state machine reads.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskView {
    pub phase: DownloadPhase,
    pub status: DownloadStatus,
    pub completion: CompletionKind,
    pub execution_generation: i64,
    pub user_paused: bool,
    pub user_cancelled: bool,
}

impl Default for TaskView {
    fn default() -> Self {
        Self {
            phase: DownloadPhase::Resolve,
            status: DownloadStatus::Queued,
            completion: CompletionKind::None,
            execution_generation: 0,
            user_paused: false,
            user_cancelled: false,
        }
    }
}

/// The asset fields the state machine reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AssetView {
    pub published: bool,
    pub failed: bool,
    pub file_availability: FileAvailability,
}

/// Download request configuration; mirrors Kotlin `DownloadConfig`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadConfig {
    pub video_quality: Option<String>,
    pub audio_only: bool,
    pub audio_track: Option<String>,
    pub include_subtitle: bool,
    pub subtitle_language: Option<String>,
    pub include_cover: bool,
    pub file_name_template: Option<String>,
    /// Subtitle/cover without a video or audio asset.
    pub attachments_only: bool,
    pub audio_bitrate: Option<i64>,
}

impl DownloadConfig {
    /// Pipe-joined identity of the config for a video; catalog hints excluded.
    pub fn fingerprint(&self, video_id: &str) -> String {
        let mut parts: Vec<String> = vec![
            video_id.to_string(),
            self.video_quality.clone().unwrap_or_default(),
            if self.audio_only { "1".to_string() } else { "0".to_string() },
            self.audio_track.clone().unwrap_or_default(),
            if self.include_subtitle { "1".to_string() } else { "0".to_string() },
            self.subtitle_language.clone().unwrap_or_default(),
            if self.include_cover { "1".to_string() } else { "0".to_string() },
            self.file_name_template.clone().unwrap_or_default(),
            if self.attachments_only { "1".to_string() } else { "0".to_string() },
        ];
        if let Some(bitrate) = self.audio_bitrate.filter(|b| *b > 0) {
            parts.push(bitrate.to_string());
        }
        parts.join("|")
    }
}

pub const MAX_SNAPSHOT_ITEMS: usize = 500;
pub const MAX_SNAPSHOT_BYTES: i64 = 1 * 1024 * 1024;
/// Native queue cap; the player queue repository stays at 50.
pub const NATIVE_QUEUE_CAP: usize = 50;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_matches_kotlin_shape() {
        let config = DownloadConfig::default();
        assert_eq!(config.fingerprint("vid1"), "vid1||0||0||0||0");
        let config = DownloadConfig {
            video_quality: Some("720p60".to_string()),
            audio_only: true,
            audio_track: Some("loc:en|original".to_string()),
            include_subtitle: true,
            subtitle_language: Some("en".to_string()),
            include_cover: true,
            file_name_template: Some("{title}".to_string()),
            attachments_only: true,
            audio_bitrate: Some(128),
        };
        assert_eq!(
            config.fingerprint("vid1"),
            "vid1|720p60|1|loc:en|original|1|en|1|{title}|1|128"
        );
    }

    #[test]
    fn fingerprint_ignores_nonpositive_bitrate() {
        let config = DownloadConfig { audio_bitrate: Some(0), ..DownloadConfig::default() };
        assert_eq!(config.fingerprint("v"), "v||0||0||0||0");
        let config = DownloadConfig { audio_bitrate: Some(-3), ..DownloadConfig::default() };
        assert_eq!(config.fingerprint("v"), "v||0||0||0||0");
    }
}
