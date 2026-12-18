//! Library models and labels. Port of the pure parts of
//! `library/domain/LibraryModels.kt`.

#[derive(Clone, Debug, PartialEq)]
pub struct AccountProfile {
    pub name: String,
    pub handle: String,
    pub avatar: String,
    pub channel_id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub id: String,
    pub video_id: String,
    pub title: String,
    pub author: String,
    pub channel_id: String,
    pub artwork: String,
    pub duration: String,
    pub progress: Option<f32>,
    pub section: String,
    pub views: String,
    /// Server token that removes this entry from watch history.
    pub remove_token: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryRow {
    History,
    Playlists,
    WatchLater,
    LikedVideos,
    Downloads,
    Queue,
}

impl LibraryRow {
    pub fn label(&self) -> &'static str {
        match self {
            LibraryRow::History => "History",
            LibraryRow::Playlists => "Playlists",
            LibraryRow::WatchLater => "Watch later",
            LibraryRow::LikedVideos => "Liked videos",
            LibraryRow::Downloads => "Downloads",
            LibraryRow::Queue => "Queue",
        }
    }

    pub fn all() -> [LibraryRow; 6] {
        [
            LibraryRow::History,
            LibraryRow::Playlists,
            LibraryRow::WatchLater,
            LibraryRow::LikedVideos,
            LibraryRow::Downloads,
            LibraryRow::Queue,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryMenuAction {
    WatchLater,
    SaveToPlaylist,
    Share,
    RemoveFromHistory,
}

impl HistoryMenuAction {
    pub fn label(&self) -> &'static str {
        match self {
            HistoryMenuAction::WatchLater => "Save to Watch later",
            HistoryMenuAction::SaveToPlaylist => "Save to playlist",
            HistoryMenuAction::Share => "Share",
            HistoryMenuAction::RemoveFromHistory => "Remove from watch history",
        }
    }

    pub fn all() -> [HistoryMenuAction; 4] {
        [
            HistoryMenuAction::WatchLater,
            HistoryMenuAction::SaveToPlaylist,
            HistoryMenuAction::Share,
            HistoryMenuAction::RemoveFromHistory,
        ]
    }
}

/// Empty-state copy from the Kotlin content models.
pub const EMPTY_HISTORY_TITLE: &str = "No videos";
pub const EMPTY_HISTORY_MESSAGE: &str = "Videos you watch will show up here.";
pub const EMPTY_COLLECTION_TITLE: &str = "No playlists";
pub const EMPTY_COLLECTION_MESSAGE: &str = "Playlists you create will show up here.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_actions_labels() {
        assert_eq!(LibraryRow::all().len(), 6);
        assert_eq!(LibraryRow::WatchLater.label(), "Watch later");
        for action in HistoryMenuAction::all() {
            assert!(!action.label().is_empty());
        }
        assert_eq!(HistoryMenuAction::RemoveFromHistory.label(), "Remove from watch history");
        assert_eq!(EMPTY_HISTORY_TITLE, "No videos");
        assert_eq!(EMPTY_COLLECTION_TITLE, "No playlists");
    }
}
