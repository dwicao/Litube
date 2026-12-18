//! Port of `settings/domain/SettingsModels.kt`.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPage {
    #[default]
    Home,
    General,
    Playback,
    Notifications,
}

impl SettingsPage {
    pub fn argument(&self) -> &'static str {
        match self {
            SettingsPage::Home => "home",
            SettingsPage::General => "general",
            SettingsPage::Playback => "playback",
            SettingsPage::Notifications => "notifications",
        }
    }

    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("general") => SettingsPage::General,
            Some("playback") => SettingsPage::Playback,
            Some("notifications") => SettingsPage::Notifications,
            _ => SettingsPage::Home,
        }
    }

    pub fn all() -> [SettingsPage; 4] {
        [
            SettingsPage::Home,
            SettingsPage::General,
            SettingsPage::Playback,
            SettingsPage::Notifications,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_roundtrip() {
        for page in SettingsPage::all() {
            assert_eq!(SettingsPage::parse(Some(page.argument())), page);
        }
        assert_eq!(SettingsPage::parse(None), SettingsPage::Home);
        assert_eq!(SettingsPage::parse(Some("bogus")), SettingsPage::Home);
        assert_eq!(SettingsPage::default(), SettingsPage::Home);
    }
}
