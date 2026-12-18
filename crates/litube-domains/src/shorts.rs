//! Shorts models and entry-preparation rules. Ports of
//! `shorts/domain/ShortsModels.kt` and the usability window in
//! `shorts/data/ShortsEntryPreparation.kt` (coroutine plumbing stays shell-side).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShortItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub channel_id: String,
    pub artwork: String,
    pub views: String,
    pub likes: String,
    pub comments: String,
    pub avatar: String,
}

impl ShortItem {
    /// Fill blank fields from a detail read of the same short; a different
    /// id never mixes fields.
    pub fn fill_from(&self, detail: &ShortItem) -> ShortItem {
        if self.id != detail.id {
            return self.clone();
        }
        fn fill(mine: &str, theirs: &str) -> String {
            if mine.is_empty() { theirs.to_string() } else { mine.to_string() }
        }
        ShortItem {
            id: self.id.clone(),
            title: fill(&self.title, &detail.title),
            author: fill(&self.author, &detail.author),
            channel_id: fill(&self.channel_id, &detail.channel_id),
            artwork: fill(&self.artwork, &detail.artwork),
            views: fill(&self.views, &detail.views),
            likes: fill(&self.likes, &detail.likes),
            comments: fill(&self.comments, &detail.comments),
            avatar: fill(&self.avatar, &detail.avatar),
        }
    }
}

/// Production Shorts overflow rows, in menu order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortsMenuAction {
    Description,
    SaveToPlaylist,
    Captions,
    AudioTrack,
    PlaybackSpeed,
    PlaybackOrder,
    Quality,
    Download,
    Share,
}

impl ShortsMenuAction {
    pub fn all() -> [ShortsMenuAction; 9] {
        [
            ShortsMenuAction::Description,
            ShortsMenuAction::SaveToPlaylist,
            ShortsMenuAction::Captions,
            ShortsMenuAction::AudioTrack,
            ShortsMenuAction::PlaybackSpeed,
            ShortsMenuAction::PlaybackOrder,
            ShortsMenuAction::Quality,
            ShortsMenuAction::Download,
            ShortsMenuAction::Share,
        ]
    }
}

/// Prepared entry work stays usable for one minute on the same identity.
pub const ENTRY_TTL_MS: i64 = 60_000;

pub fn entry_usable(generation: i64, identity: i64, started_ms: i64, now_ms: i64, cancelled: bool) -> bool {
    generation == identity && now_ms.wrapping_sub(started_ms) < ENTRY_TTL_MS && !cancelled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_from_same_id_only() {
        let base = ShortItem { id: "s1".to_string(), title: "Mine".to_string(), ..ShortItem::default() };
        let detail = ShortItem {
            id: "s1".to_string(),
            title: "Theirs".to_string(),
            author: "Author".to_string(),
            ..ShortItem::default()
        };
        let filled = base.fill_from(&detail);
        assert_eq!(filled.title, "Mine");
        assert_eq!(filled.author, "Author");
        let other = ShortItem { id: "s2".to_string(), author: "Nope".to_string(), ..ShortItem::default() };
        assert_eq!(base.fill_from(&other), base);
        assert_eq!(ShortsMenuAction::all().len(), 9);
    }

    #[test]
    fn entry_window() {
        assert!(entry_usable(3, 3, 1_000, 60_999, false));
        assert!(!entry_usable(3, 3, 1_000, 61_000, false));
        assert!(!entry_usable(3, 4, 1_000, 2_000, false));
        assert!(!entry_usable(3, 3, 1_000, 2_000, true));
    }
}
