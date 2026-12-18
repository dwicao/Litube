//! Community-post models and poll display rules. Port of the pure parts of
//! `post/domain/PostModels.kt` and the poll row rendering decisions in
//! `post/presentation/PostPollChoices.kt`.

use crate::watch::VideoRating;

/// Stable identity for a community post; a post is never addressed by index.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PostIdentity {
    pub channel_id: String,
    pub post_id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PostPollOption {
    pub text: String,
    pub image: Option<String>,
    pub percentage: Option<String>,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PostPollData {
    pub options: Vec<PostPollOption>,
    pub total: String,
    pub voted: bool,
}

/// A poll tap is live only while no vote is pending.
pub fn poll_tap_enabled(pending: bool) -> bool {
    !pending
}

/// The trailing slot shows the pending spinner for the tapped option, else
/// the percentage once the user has voted.
pub fn poll_trailing_shows_percentage(poll: &PostPollData, option_index: usize, pending_option: Option<usize>) -> bool {
    if pending_option == Some(option_index) {
        return false;
    }
    poll.voted
        && poll
            .options
            .get(option_index)
            .and_then(|option| option.percentage.as_deref())
            .map_or(false, |text| !text.is_empty())
}

pub fn poll_total_visible(poll: &PostPollData) -> bool {
    !poll.total.trim().is_empty()
}

/// Caller's displayed rating decides the intent, independent of capability reads.
pub fn next_rating(displayed: VideoRating, liked: bool) -> VideoRating {
    let _ = displayed;
    if liked { VideoRating::Like } else { VideoRating::Dislike }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostMenuAction {
    Report,
}

impl PostMenuAction {
    pub fn label(&self) -> &'static str {
        match self {
            PostMenuAction::Report => "Report",
        }
    }
}

/// Layout anchors measured on the public mobile post page at 390 CSS px.
pub mod layout {
    pub const PAGE_INSET: f32 = 12.0;
    pub const AVATAR_SLOT: f32 = 48.0;
    pub const AVATAR: f32 = 40.0;
    pub const BODY_SIZE: f32 = 16.0;
    pub const BODY_LINE: f32 = 22.0;
    pub const BODY_MAX_LINES: i32 = 3;
    pub const IMAGE_INSET: f32 = 48.0;
    pub const IMAGE_GAP: f32 = 12.0;
    pub const IMAGE_RADIUS: f32 = 12.0;
    pub const COUNTER_WIDTH: f32 = 36.0;
    pub const COUNTER_HEIGHT: f32 = 24.0;
    pub const FEEDBACK_HEIGHT: f32 = 40.0;
    pub const DETAIL_TOOLBAR: f32 = 48.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll(voted: bool) -> PostPollData {
        PostPollData {
            options: vec![
                PostPollOption { text: "A".to_string(), image: None, percentage: Some("60%".to_string()), selected: false },
                PostPollOption { text: "B".to_string(), image: None, percentage: None, selected: true },
            ],
            total: "1,234 votes".to_string(),
            voted,
        }
    }

    #[test]
    fn poll_display_rules() {
        assert!(poll_tap_enabled(false));
        assert!(!poll_tap_enabled(true));
        assert!(poll_trailing_shows_percentage(&poll(true), 0, None));
        assert!(!poll_trailing_shows_percentage(&poll(false), 0, None));
        assert!(!poll_trailing_shows_percentage(&poll(true), 0, Some(0)));
        assert!(!poll_trailing_shows_percentage(&poll(true), 1, None));
        assert!(!poll_trailing_shows_percentage(&poll(true), 9, None));
        assert!(poll_total_visible(&poll(false)));
        assert!(!poll_total_visible(&PostPollData::default()));
    }

    #[test]
    fn identity_rating_and_layout() {
        let identity = PostIdentity { channel_id: "UC1".to_string(), post_id: "Ugkx".to_string() };
        assert_eq!(identity.post_id, "Ugkx");
        assert_eq!(next_rating(VideoRating::None, true), VideoRating::Like);
        assert_eq!(next_rating(VideoRating::Like, false), VideoRating::Dislike);
        assert_eq!(PostMenuAction::Report.label(), "Report");
        assert_eq!(layout::BODY_MAX_LINES, 3);
        assert_eq!(layout::AVATAR, 40.0);
    }
}
