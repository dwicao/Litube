//! Port of `explore/domain/ExploreModels.kt` decision helpers.

use crate::home::{automatic_paging_paused, AppendState};

/// The four category containers the explore entry hosts; no others exist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExploreCategory {
    #[default]
    Music,
    Gaming,
    News,
    Sports,
}

impl ExploreCategory {
    pub fn label(&self) -> &'static str {
        match self {
            ExploreCategory::Music => "Music",
            ExploreCategory::Gaming => "Gaming",
            ExploreCategory::News => "News",
            ExploreCategory::Sports => "Sports",
        }
    }

    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some(value) if value.eq_ignore_ascii_case("gaming") => ExploreCategory::Gaming,
            Some(value) if value.eq_ignore_ascii_case("news") => ExploreCategory::News,
            Some(value) if value.eq_ignore_ascii_case("sports") => ExploreCategory::Sports,
            _ => ExploreCategory::Music,
        }
    }

    pub fn all() -> [ExploreCategory; 4] {
        [
            ExploreCategory::Music,
            ExploreCategory::Gaming,
            ExploreCategory::News,
            ExploreCategory::Sports,
        ]
    }
}

/// One server shelf rendered as a carousel row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExploreSection {
    pub title: Option<String>,
    pub video_count: usize,
    pub next_key: Option<String>,
    pub append: AppendState,
    pub playlist_count: usize,
    pub empty_auto_loads: i32,
}

impl Default for AppendState {
    fn default() -> Self {
        AppendState::Idle
    }
}

impl ExploreSection {
    pub fn automatic_paging_paused(&self) -> bool {
        automatic_paging_paused(self.empty_auto_loads)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExploreNavigation {
    Watch { video_id: String },
    Channel { channel_id: String },
    Playlist { playlist_id: String },
    OpenVerification { challenge_url: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_parse_defaults_to_music() {
        assert_eq!(ExploreCategory::parse(Some("gaming")), ExploreCategory::Gaming);
        assert_eq!(ExploreCategory::parse(Some("GAMING")), ExploreCategory::Gaming);
        assert_eq!(ExploreCategory::parse(Some("News")), ExploreCategory::News);
        assert_eq!(ExploreCategory::parse(Some("sports")), ExploreCategory::Sports);
        assert_eq!(ExploreCategory::parse(Some("bogus")), ExploreCategory::Music);
        assert_eq!(ExploreCategory::parse(None), ExploreCategory::Music);
        assert_eq!(ExploreCategory::default(), ExploreCategory::Music);
        for category in ExploreCategory::all() {
            assert_eq!(ExploreCategory::parse(Some(category.label())), category);
        }
    }

    #[test]
    fn section_paging_pause() {
        let mut section = ExploreSection::default();
        assert!(!section.automatic_paging_paused());
        section.empty_auto_loads = 3;
        assert!(section.automatic_paging_paused());
        assert_eq!(section.append, AppendState::Idle);
    }
}
