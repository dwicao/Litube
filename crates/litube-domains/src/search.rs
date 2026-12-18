//! Search models and layout math. Port of the pure parts of
//! `search/domain/SearchModels.kt`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchResultType {
    All,
    Shorts,
    Channels,
    Playlists,
}

impl SearchResultType {
    pub fn label(&self) -> &'static str {
        match self {
            SearchResultType::All => "All",
            SearchResultType::Shorts => "Shorts",
            SearchResultType::Channels => "Channels",
            SearchResultType::Playlists => "Playlists",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchUploadDate {
    Anytime,
    Today,
    ThisWeek,
    ThisMonth,
    ThisYear,
}

impl SearchUploadDate {
    pub fn label(&self) -> &'static str {
        match self {
            SearchUploadDate::Anytime => "Anytime",
            SearchUploadDate::Today => "Today",
            SearchUploadDate::ThisWeek => "This week",
            SearchUploadDate::ThisMonth => "This month",
            SearchUploadDate::ThisYear => "This year",
        }
    }

    pub fn max_age_days(&self) -> Option<i64> {
        match self {
            SearchUploadDate::Anytime => None,
            SearchUploadDate::Today => Some(1),
            SearchUploadDate::ThisWeek => Some(7),
            SearchUploadDate::ThisMonth => Some(31),
            SearchUploadDate::ThisYear => Some(365),
        }
    }

    /// Fixture-age filter predicate: unknown ages only pass Anytime.
    pub fn allows_age(&self, uploaded_days: Option<i64>) -> bool {
        match self.max_age_days() {
            None => true,
            Some(max) => uploaded_days.map_or(false, |age| age <= max),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchResult {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: String,
    pub views: String,
    pub age: String,
    pub duration: String,
    pub artwork: String,
    pub badge: Option<String>,
    pub progress: Option<f32>,
    pub uploaded_days: Option<i64>,
    pub avatar: Option<String>,
    pub not_interested_token: Option<String>,
    pub dont_recommend_token: Option<String>,
    pub feedback_generation: Option<i64>,
}

impl SearchResult {
    /// Completes partial renderers without rolling back resolved fields or
    /// menu capabilities (tokens are never filled from the other result).
    pub fn with_missing_display_from(&self, other: &SearchResult) -> SearchResult {
        fn fill(mine: &str, theirs: &str) -> String {
            if mine.trim().is_empty() { theirs.to_string() } else { mine.to_string() }
        }
        SearchResult {
            id: self.id.clone(),
            title: fill(&self.title, &other.title),
            channel: fill(&self.channel, &other.channel),
            channel_id: fill(&self.channel_id, &other.channel_id),
            views: fill(&self.views, &other.views),
            age: fill(&self.age, &other.age),
            duration: fill(&self.duration, &other.duration),
            artwork: fill(&self.artwork, &other.artwork),
            badge: self.badge.clone(),
            progress: self.progress,
            uploaded_days: self.uploaded_days,
            avatar: self
                .avatar
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| other.avatar.clone().filter(|s| !s.trim().is_empty())),
            not_interested_token: self.not_interested_token.clone(),
            dont_recommend_token: self.dont_recommend_token.clone(),
            feedback_generation: self.feedback_generation,
        }
    }
}

// Layout anchors sampled on the public mobile search page.
pub mod layout {
    pub const COLUMN_MAX_WIDTH: f32 = 840.0;
    pub const FULL_BLEED_MAX_WIDTH: f32 = 550.0;
    pub const LIST_ITEM_SPACING: f32 = 12.0;
    pub const STACKED_ITEM_SPACING: f32 = 24.0;

    pub fn list_lockup(width: f32, height: f32) -> bool {
        width >= 416.0 && width > height && (width * 9.0 >= height * 13.0 || width >= 931.0)
    }

    pub fn column_width(width: f32) -> f32 {
        width.min(COLUMN_MAX_WIDTH)
    }

    pub fn column_inset(width: f32) -> f32 {
        ((width - column_width(width)) / 2.0).max(0.0)
    }

    pub fn full_bleed(width: f32) -> bool {
        width < FULL_BLEED_MAX_WIDTH
    }

    pub fn stacked_thumbnail_inset(width: f32, height: f32) -> f32 {
        if width < 300.0 {
            8.0
        } else if width <= 330.0 || !full_bleed(width) || width > height {
            12.0
        } else {
            0.0
        }
    }

    pub fn stacked_thumbnail_width(width: f32, height: f32) -> f32 {
        column_width(width) - stacked_thumbnail_inset(width, height) * 2.0
    }

    pub fn details_start(width: f32) -> f32 {
        if (300.0..=330.0).contains(&width) {
            24.0
        } else {
            12.0
        }
    }

    pub fn details_end(width: f32, height: f32) -> f32 {
        if (331.0..FULL_BLEED_MAX_WIDTH).contains(&width) && width <= height {
            0.0
        } else {
            12.0
        }
    }

    pub fn stacked_thumbnail_height(width: f32, height: f32) -> f32 {
        if width < 300.0 {
            (width - 16.0) * 9.0 / 16.0
        } else {
            (column_width(width) - if width > height && width > 330.0 { 48.0 } else { 24.0 }) * 9.0 / 16.0
                + if full_bleed(width) && width <= height { 13.0 } else { 0.0 }
        }
    }

    pub fn stacked_thumbnail_radius(width: f32, height: f32) -> f32 {
        if full_bleed(width) || width > height {
            0.0
        } else {
            12.0
        }
    }

    pub fn stacked_menu_size(width: f32, height: f32) -> f32 {
        if full_bleed(width) || width > height && width < 931.0 {
            48.0
        } else {
            40.0
        }
    }

    pub fn menu_size(width: f32, height: f32) -> f32 {
        stacked_menu_size(width, height)
    }

    pub fn list_top_inset(width: f32) -> f32 {
        if full_bleed(width) { 0.0 } else { 12.0 }
    }

    pub fn item_spacing(width: f32, height: f32) -> f32 {
        if list_lockup(width, height) {
            LIST_ITEM_SPACING
        } else {
            STACKED_ITEM_SPACING
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_date_filter() {
        assert_eq!(SearchUploadDate::ThisWeek.max_age_days(), Some(7));
        assert_eq!(SearchUploadDate::Anytime.max_age_days(), None);
        assert!(SearchUploadDate::Today.allows_age(Some(1)));
        assert!(!SearchUploadDate::Today.allows_age(Some(2)));
        assert!(SearchUploadDate::Anytime.allows_age(None));
        assert!(!SearchUploadDate::ThisYear.allows_age(None));
        assert_eq!(SearchResultType::Channels.label(), "Channels");
    }

    #[test]
    fn missing_display_fill_keeps_tokens() {
        let mine = SearchResult {
            id: "v1".to_string(),
            title: "Mine".to_string(),
            not_interested_token: Some("tok".to_string()),
            ..SearchResult::default()
        };
        let other = SearchResult {
            id: "v1".to_string(),
            title: "Theirs".to_string(),
            channel: "Chan".to_string(),
            avatar: Some("https://img/a".to_string()),
            not_interested_token: Some("other-tok".to_string()),
            ..SearchResult::default()
        };
        let filled = mine.with_missing_display_from(&other);
        assert_eq!(filled.title, "Mine");
        assert_eq!(filled.channel, "Chan");
        assert_eq!(filled.avatar.as_deref(), Some("https://img/a"));
        assert_eq!(filled.not_interested_token.as_deref(), Some("tok"));
    }

    #[test]
    fn layout_math() {
        use layout::*;
        assert!(list_lockup(1200.0, 600.0));
        assert!(!list_lockup(400.0, 800.0));
        assert_eq!(column_width(1200.0), 840.0);
        assert_eq!(column_width(400.0), 400.0);
        assert_eq!(column_inset(1200.0), 180.0);
        assert_eq!(column_inset(400.0), 0.0);
        assert!(full_bleed(549.0));
        assert!(!full_bleed(550.0));
        assert_eq!(stacked_thumbnail_inset(280.0, 800.0), 8.0);
        assert_eq!(stacked_thumbnail_inset(320.0, 800.0), 12.0);
        assert_eq!(stacked_thumbnail_inset(400.0, 800.0), 0.0);
        assert_eq!(details_start(320.0), 24.0);
        assert_eq!(details_start(400.0), 12.0);
        assert_eq!(details_end(400.0, 800.0), 0.0);
        assert_eq!(details_end(600.0, 800.0), 12.0);
        assert_eq!(stacked_thumbnail_radius(400.0, 800.0), 0.0);
        assert_eq!(stacked_thumbnail_radius(800.0, 1000.0), 12.0);
        assert_eq!(stacked_menu_size(400.0, 800.0), 48.0);
        assert_eq!(stacked_menu_size(1200.0, 600.0), 40.0);
        assert_eq!(menu_size(1200.0, 600.0), 40.0);
        assert_eq!(list_top_inset(400.0), 0.0);
        assert_eq!(list_top_inset(600.0), 12.0);
        assert_eq!(item_spacing(1200.0, 600.0), 12.0);
        assert_eq!(item_spacing(400.0, 800.0), 24.0);
        // 390dp phone: (390-24)*9/16 + 13 (full-bleed portrait bonus).
        let height = stacked_thumbnail_height(390.0, 800.0);
        assert!((height - ((390.0 - 24.0) * 9.0 / 16.0 + 13.0)).abs() < 0.001);
        assert_eq!(stacked_thumbnail_width(400.0, 800.0), 400.0);
    }
}
