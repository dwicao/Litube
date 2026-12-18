//! Playlist models and enumeration cap. Port of the pure parts of
//! `playlist/domain/PlaylistModels.kt`.

/// YouTube's playlist browse cap; enumeration stops here and says so.
pub const MAX_ENTRIES: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct PlaylistSummary {
    pub id: String,
    pub title: String,
    pub owner: String,
    pub channel_id: String,
    pub video_count: Option<i64>,
    pub artwork: String,
    pub views: String,
    /// Days since last update; null when unknown. Never fabricate zero.
    pub updated_days: Option<i64>,
    pub video_count_text: Option<String>,
    /// Device-stored list (Watch later on this device, local collections).
    pub local: bool,
}

impl PlaylistSummary {
    pub fn count_label(&self) -> Option<String> {
        match &self.video_count_text {
            Some(text) => Some(text.clone()),
            None => self.video_count.map(|count| format!("{count} videos")),
        }
    }
}

/// True once enumeration has loaded the whole browsable cap.
pub fn enumeration_capped(loaded: usize) -> bool {
    loaded >= MAX_ENTRIES
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistDestination {
    Home,
    Shorts,
    Subscriptions,
    You,
}

impl PlaylistDestination {
    pub fn label(&self) -> &'static str {
        match self {
            PlaylistDestination::Home => "Home",
            PlaylistDestination::Shorts => "Shorts",
            PlaylistDestination::Subscriptions => "Subscriptions",
            PlaylistDestination::You => "You",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(video_count: Option<i64>, text: Option<&str>) -> PlaylistSummary {
        PlaylistSummary {
            id: "PL1".to_string(),
            title: "Mix".to_string(),
            owner: "Me".to_string(),
            channel_id: "UCx".to_string(),
            video_count,
            artwork: String::new(),
            views: String::new(),
            updated_days: None,
            video_count_text: text.map(str::to_string),
            local: false,
        }
    }

    #[test]
    fn count_label_prefers_text_then_count() {
        assert_eq!(summary(None, Some("12 videos")).count_label().unwrap(), "12 videos");
        assert_eq!(summary(Some(3), None).count_label().unwrap(), "3 videos");
        assert_eq!(summary(None, None), summary(None, None));
        assert_eq!(summary(None, None).count_label(), None);
        assert!(enumeration_capped(1000));
        assert!(!enumeration_capped(999));
        assert_eq!(PlaylistDestination::You.label(), "You");
    }
}
