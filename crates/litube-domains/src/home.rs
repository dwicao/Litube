//! Home feed models and layout rules. Port of the pure parts of
//! `home/domain/HomeModels.kt` (repository/overlay state machines that need
//! Android stay in the shell; their enums' decision helpers live here).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendState {
    Idle,
    Loading,
    Failed,
}

/// Automatic paging stops after this many empty automatic loads.
pub const MAX_EMPTY_AUTO_LOADS: i32 = 3;

pub fn automatic_paging_paused(empty_auto_loads: i32) -> bool {
    empty_auto_loads >= MAX_EMPTY_AUTO_LOADS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeCatalog {
    Popular,
    MusicCharts,
    Gaming,
    Sports,
    News,
}

impl HomeCatalog {
    pub fn filter(&self) -> &'static str {
        match self {
            HomeCatalog::Popular => "All",
            HomeCatalog::MusicCharts => "Music charts",
            HomeCatalog::Gaming => "Gaming",
            HomeCatalog::Sports => "Sports",
            HomeCatalog::News => "News",
        }
    }

    pub fn all() -> [HomeCatalog; 5] {
        [
            HomeCatalog::Popular,
            HomeCatalog::MusicCharts,
            HomeCatalog::Gaming,
            HomeCatalog::Sports,
            HomeCatalog::News,
        ]
    }

    pub fn filters() -> Vec<&'static str> {
        Self::all().iter().map(|catalog| catalog.filter()).collect()
    }

    pub fn for_filter(filter: &str) -> Option<Self> {
        Self::all().into_iter().find(|catalog| catalog.filter() == filter)
    }
}

/// Display fields of a feed video card; `with_missing_display_from` fills
/// blanks from a second renderer of the same video without rolling back
/// resolved fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeedVideo {
    pub id: String,
    pub title: String,
    pub author: String,
    pub metadata: String,
    pub artwork: String,
    pub duration: String,
    pub channel_id: String,
    pub live: bool,
    pub progress: Option<f32>,
    pub age: Option<String>,
    pub is_new: bool,
    pub avatar: Option<String>,
    pub short: bool,
}

impl FeedVideo {
    pub fn with_missing_display_from(&self, other: &FeedVideo) -> FeedVideo {
        fn fill(mine: &str, theirs: &str) -> String {
            if mine.trim().is_empty() { theirs.to_string() } else { mine.to_string() }
        }
        fn fill_opt(mine: &Option<String>, theirs: &Option<String>) -> Option<String> {
            mine.clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| theirs.clone().filter(|s| !s.trim().is_empty()))
        }
        FeedVideo {
            id: self.id.clone(),
            title: fill(&self.title, &other.title),
            author: fill(&self.author, &other.author),
            metadata: fill(&self.metadata, &other.metadata),
            artwork: fill(&self.artwork, &other.artwork),
            duration: fill(&self.duration, &other.duration),
            channel_id: fill(&self.channel_id, &other.channel_id),
            live: self.live,
            progress: self.progress,
            age: fill_opt(&self.age, &other.age),
            is_new: self.is_new,
            avatar: fill_opt(&self.avatar, &other.avatar),
            short: self.short,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedMenuAction {
    Queue,
    Download,
    WatchLater,
    SaveToPlaylist,
    Share,
    NotInterested,
    DontRecommend,
    SendFeedback,
    ShowFewerShorts,
    Report,
    SaveToLibrary,
}

impl FeedMenuAction {
    pub fn label(&self) -> &'static str {
        match self {
            FeedMenuAction::Queue => "Add to queue",
            FeedMenuAction::Download => "Download",
            FeedMenuAction::WatchLater => "Save to Watch later",
            FeedMenuAction::SaveToPlaylist => "Save to playlist",
            FeedMenuAction::Share => "Share",
            FeedMenuAction::NotInterested => "Not interested",
            FeedMenuAction::DontRecommend => "Don't recommend channel",
            FeedMenuAction::SendFeedback => "Send feedback",
            FeedMenuAction::ShowFewerShorts => "Show fewer Shorts",
            FeedMenuAction::Report => "Report",
            FeedMenuAction::SaveToLibrary => "Save to Library",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedMenuKind {
    Video,
    Short,
    Shorts,
    Post,
    Mix,
}

impl FeedMenuKind {
    pub fn actions(&self) -> Vec<FeedMenuAction> {
        use FeedMenuAction::*;
        match self {
            FeedMenuKind::Video => vec![Queue, Download, WatchLater, SaveToPlaylist, Share, NotInterested, DontRecommend],
            FeedMenuKind::Short => vec![NotInterested, SendFeedback],
            FeedMenuKind::Shorts => vec![ShowFewerShorts],
            FeedMenuKind::Post => vec![Report],
            FeedMenuKind::Mix => vec![SaveToLibrary, Share, NotInterested],
        }
    }

    /// Production rows: feedback needs a signed-in session and its token.
    pub fn production_actions(
        &self,
        signed_in: bool,
        has_not_interested_token: bool,
        has_dont_recommend_token: bool,
    ) -> Vec<FeedMenuAction> {
        use FeedMenuAction::*;
        match self {
            FeedMenuKind::Video => {
                let mut actions = vec![Queue, Download, WatchLater, SaveToPlaylist, Share];
                if signed_in && has_not_interested_token {
                    actions.push(NotInterested);
                }
                if signed_in && has_dont_recommend_token {
                    actions.push(DontRecommend);
                }
                actions
            }
            FeedMenuKind::Mix => vec![Share],
            FeedMenuKind::Short | FeedMenuKind::Shorts | FeedMenuKind::Post => Vec::new(),
        }
    }

    pub fn visible_actions(
        &self,
        live: bool,
        signed_in: bool,
        has_not_interested_token: bool,
        has_dont_recommend_token: bool,
    ) -> Vec<FeedMenuAction> {
        if live {
            self.production_actions(signed_in, has_not_interested_token, has_dont_recommend_token)
        } else {
            self.actions()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeFeedbackKind {
    NotInterested,
    DontRecommend,
    SendFeedback,
    Report,
}

impl HomeFeedbackKind {
    pub fn title(&self) -> &'static str {
        match self {
            HomeFeedbackKind::NotInterested | HomeFeedbackKind::DontRecommend => "Tell us why",
            HomeFeedbackKind::SendFeedback => "Send feedback",
            HomeFeedbackKind::Report => "Report post",
        }
    }

    pub fn reasons(&self) -> &'static [&'static str] {
        match self {
            HomeFeedbackKind::NotInterested => {
                &["I'm not interested in this video", "It's repetitive", "I've already seen it"]
            }
            HomeFeedbackKind::DontRecommend => {
                &["I don't like this channel", "This channel is misleading", "I've already seen enough"]
            }
            HomeFeedbackKind::SendFeedback => {
                &["Not interested", "Inappropriate", "Misleading", "Something else"]
            }
            HomeFeedbackKind::Report => &["Spam or misleading", "Harmful content", "Something else"],
        }
    }
}

/// Search-box suggestions for a non-blank query (trimmed, de-duplicated).
pub fn suggestions(query: &str) -> Vec<String> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let trimmed = query.trim();
    let mut out: Vec<String> = vec![
        trimmed.to_string(),
        format!("{trimmed} documentary"),
        format!("{trimmed} music"),
        format!("{trimmed} live"),
    ];
    out.dedup();
    out
}

/// Layout dimensions use the available window bounds in dp.
pub mod layout {
    pub fn columns(width: f32) -> i32 {
        if width < 528.0 {
            1
        } else if width < 994.0 {
            2
        } else if width < 1320.0 {
            3
        } else if width < 1646.0 {
            4
        } else if width < 1972.0 {
            5
        } else {
            6
        }
    }

    pub fn outer_padding(width: f32) -> f32 {
        if width < 528.0 { 0.0 } else { 16.0 }
    }

    pub fn shorts_columns(width: f32) -> i32 {
        if width < 600.0 {
            2
        } else {
            columns(width) * 2
        }
    }

    pub fn menu_width(width: f32, height: f32) -> f32 {
        if width >= 416.0 && width > height && (width * 9.0 >= height * 13.0 || width >= 931.0) {
            400.0
        } else {
            (width - 16.0).max(0.0)
        }
    }

    pub const CHIPS: [&str; 9] = [
        "All",
        "Music",
        "Mixes",
        "Gaming",
        "Live",
        "Nature",
        "Podcasts",
        "Recently uploaded",
        "New to you",
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_filters() {
        assert_eq!(HomeCatalog::filters().len(), 5);
        assert_eq!(HomeCatalog::for_filter("Gaming"), Some(HomeCatalog::Gaming));
        assert_eq!(HomeCatalog::for_filter("Jazz"), None);
        assert_eq!(HomeCatalog::Popular.filter(), "All");
    }

    #[test]
    fn missing_display_fills_blanks_only() {
        let mine = FeedVideo { id: "v".to_string(), title: "Mine".to_string(), age: Some(" ".to_string()), ..FeedVideo::default() };
        let other = FeedVideo {
            id: "v".to_string(),
            title: "Theirs".to_string(),
            author: "Author".to_string(),
            age: Some("2 days ago".to_string()),
            avatar: Some("https://img/avatar".to_string()),
            ..FeedVideo::default()
        };
        let filled = mine.with_missing_display_from(&other);
        assert_eq!(filled.title, "Mine");
        assert_eq!(filled.author, "Author");
        assert_eq!(filled.age.as_deref(), Some("2 days ago"));
        assert_eq!(filled.avatar.as_deref(), Some("https://img/avatar"));
    }

    #[test]
    fn menu_actions_live_vs_fixture() {
        use FeedMenuAction::*;
        let fixture = FeedMenuKind::Video.visible_actions(false, false, false, false);
        assert_eq!(fixture.len(), 7);
        let anonymous = FeedMenuKind::Video.visible_actions(true, false, true, true);
        assert_eq!(anonymous, vec![Queue, Download, WatchLater, SaveToPlaylist, Share]);
        let signed = FeedMenuKind::Video.visible_actions(true, true, true, false);
        assert!(signed.contains(&NotInterested));
        assert!(!signed.contains(&DontRecommend));
        assert_eq!(FeedMenuKind::Mix.production_actions(true, true, true), vec![Share]);
        assert!(FeedMenuKind::Post.production_actions(true, true, true).is_empty());
        assert_eq!(FeedMenuKind::Short.actions(), vec![NotInterested, SendFeedback]);
        assert_eq!(FeedMenuAction::WatchLater.label(), "Save to Watch later");
    }

    #[test]
    fn feedback_reasons_and_suggestions() {
        assert_eq!(HomeFeedbackKind::Report.reasons().len(), 3);
        assert_eq!(HomeFeedbackKind::NotInterested.title(), "Tell us why");
        assert!(suggestions("").is_empty());
        assert!(suggestions("   ").is_empty());
        assert_eq!(
            suggestions("  lofi "),
            vec!["lofi".to_string(), "lofi documentary".to_string(), "lofi music".to_string(), "lofi live".to_string()]
        );
    }

    #[test]
    fn layout_math() {
        assert_eq!(layout::columns(400.0), 1);
        assert_eq!(layout::columns(528.0), 2);
        assert_eq!(layout::columns(1000.0), 3);
        assert_eq!(layout::columns(2000.0), 6);
        assert_eq!(layout::outer_padding(400.0), 0.0);
        assert_eq!(layout::outer_padding(800.0), 16.0);
        assert_eq!(layout::shorts_columns(500.0), 2);
        assert_eq!(layout::shorts_columns(1000.0), 6);
        assert_eq!(layout::menu_width(1200.0, 600.0), 400.0);
        assert_eq!(layout::menu_width(400.0, 800.0), 384.0);
        assert_eq!(layout::menu_width(10.0, 800.0), 0.0);
        assert_eq!(layout::CHIPS.len(), 9);
        assert!(automatic_paging_paused(3));
        assert!(!automatic_paging_paused(2));
    }
}
