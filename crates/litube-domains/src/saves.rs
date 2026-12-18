//! Port of `saves/domain/SaveModels.kt` models. Selecting a target never
//! mutates local fixture state; the host records the request.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavePlaylist {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveDestination {
    WatchLater,
    Playlist { id: String, title: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewPlaylistDraft {
    pub title: String,
    pub description: String,
}

/// Server-backed playlist entry for the live save sheet; `contains` is the
/// server's own flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveChoice {
    pub id: String,
    pub title: String,
    pub contains: bool,
}

impl SaveChoice {
    /// The state a tap on this row requests: the inverse of the server flag.
    pub fn toggled_contains(&self) -> bool {
        !self.contains
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_defaults_empty() {
        let draft = NewPlaylistDraft::default();
        assert!(draft.title.is_empty());
        assert!(draft.description.is_empty());
    }

    #[test]
    fn choice_toggle_inverts_server_flag() {
        let choice = SaveChoice { id: "pl1".to_string(), title: "Favs".to_string(), contains: false };
        assert!(choice.toggled_contains());
        let saved = SaveChoice { contains: true, ..choice };
        assert!(!saved.toggled_contains());
        let destination = SaveDestination::Playlist { id: "pl1".to_string(), title: "Favs".to_string() };
        assert_eq!(destination, SaveDestination::Playlist { id: "pl1".to_string(), title: "Favs".to_string() });
        assert_ne!(destination, SaveDestination::WatchLater);
    }
}
