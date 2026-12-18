//! Subscriptions chips and layout. Port of the pure parts of
//! `subscriptions/domain/SubscriptionsModels.kt`.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubscriptionsChip {
    #[default]
    All,
    Today,
    ContinueWatching,
    Unwatched,
    Live,
    Posts,
}

impl SubscriptionsChip {
    pub fn label(&self) -> &'static str {
        match self {
            SubscriptionsChip::All => "All",
            SubscriptionsChip::Today => "Today",
            SubscriptionsChip::ContinueWatching => "Continue watching",
            SubscriptionsChip::Unwatched => "Unwatched",
            SubscriptionsChip::Live => "Live",
            SubscriptionsChip::Posts => "Posts",
        }
    }

    pub fn all() -> [SubscriptionsChip; 6] {
        [
            SubscriptionsChip::All,
            SubscriptionsChip::Today,
            SubscriptionsChip::ContinueWatching,
            SubscriptionsChip::Unwatched,
            SubscriptionsChip::Live,
            SubscriptionsChip::Posts,
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SubscribedChannel {
    pub channel_id: String,
    pub name: String,
    pub avatar: String,
    pub metadata: String,
    pub has_new_content: bool,
    /// The server's FEsubscriptions channel filter, independent of navigation.
    pub subscription_params: Option<String>,
}

/// Layout dimensions use the available window bounds in dp (same grid as home).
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_and_layout() {
        assert_eq!(SubscriptionsChip::all().len(), 6);
        assert_eq!(SubscriptionsChip::default(), SubscriptionsChip::All);
        assert_eq!(SubscriptionsChip::ContinueWatching.label(), "Continue watching");
        assert_eq!(layout::columns(320.0), 1);
        assert_eq!(layout::columns(1400.0), 4);
        assert_eq!(layout::columns(2100.0), 6);
        assert_eq!(layout::outer_padding(320.0), 0.0);
        assert_eq!(layout::outer_padding(600.0), 16.0);
        let channel = SubscribedChannel {
            channel_id: "UC1".to_string(),
            name: "Chan".to_string(),
            avatar: String::new(),
            metadata: String::new(),
            has_new_content: true,
            subscription_params: None,
        };
        assert!(channel.has_new_content);
    }
}
