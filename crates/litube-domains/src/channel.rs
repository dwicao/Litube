//! Port of `channel/data/ChannelScenario.kt` and the pagination predicate
//! from `channel/presentation/ChannelPagination.kt` (the Compose `flow`
//! plumbing itself stays in the shell).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelScenario {
    Content,
    Empty,
    Loading,
    Error,
}

impl ChannelScenario {
    pub fn argument(&self) -> &'static str {
        match self {
            ChannelScenario::Content => "content",
            ChannelScenario::Empty => "empty",
            ChannelScenario::Loading => "loading",
            ChannelScenario::Error => "error",
        }
    }

    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("empty") => ChannelScenario::Empty,
            Some("loading") => ChannelScenario::Loading,
            Some("error") => ChannelScenario::Error,
            _ => ChannelScenario::Content,
        }
    }

    /// Mirrors `initialContent`: Content and Loading start in the loading
    /// state, Empty in a ready-but-empty page, Error as failed.
    pub fn initial_kind(&self) -> &'static str {
        match self {
            ChannelScenario::Content | ChannelScenario::Loading => "loading",
            ChannelScenario::Empty => "ready-empty",
            ChannelScenario::Error => "failed",
        }
    }

    pub fn loads_content(&self) -> bool {
        matches!(self, ChannelScenario::Content)
    }
}

/// Near-end pagination gate: loading and failure never auto-retry.
pub fn should_load_more(can_page: bool, append_idle: bool, total_items: i32, last_visible: i32) -> bool {
    can_page && append_idle && total_items > 0 && last_visible >= total_items - 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_arguments_roundtrip() {
        for scenario in [
            ChannelScenario::Content,
            ChannelScenario::Empty,
            ChannelScenario::Loading,
            ChannelScenario::Error,
        ] {
            assert_eq!(ChannelScenario::parse(Some(scenario.argument())), scenario);
        }
        assert_eq!(ChannelScenario::parse(None), ChannelScenario::Content);
        assert_eq!(ChannelScenario::parse(Some("bogus")), ChannelScenario::Content);
        assert_eq!(ChannelScenario::Content.initial_kind(), "loading");
        assert_eq!(ChannelScenario::Loading.initial_kind(), "loading");
        assert_eq!(ChannelScenario::Empty.initial_kind(), "ready-empty");
        assert_eq!(ChannelScenario::Error.initial_kind(), "failed");
        assert!(ChannelScenario::Content.loads_content());
        assert!(!ChannelScenario::Empty.loads_content());
    }

    #[test]
    fn pagination_requires_idle_near_end() {
        assert!(should_load_more(true, true, 20, 16));
        assert!(should_load_more(true, true, 20, 19));
        assert!(!should_load_more(true, true, 20, 15));
        assert!(!should_load_more(false, true, 20, 19));
        assert!(!should_load_more(true, false, 20, 19));
        assert!(!should_load_more(true, true, 0, -1));
    }
}
