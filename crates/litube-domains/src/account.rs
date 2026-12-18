//! Port of `account/domain/AccountModels.kt` and the sign-in URL constant.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountMenuAction {
    ViewChannel,
    SwitchAccount,
    Settings,
    About,
    SignOut,
}

impl AccountMenuAction {
    pub fn label(&self) -> &'static str {
        match self {
            AccountMenuAction::ViewChannel => "View channel",
            AccountMenuAction::SwitchAccount => "Switch account",
            AccountMenuAction::Settings => "Settings",
            AccountMenuAction::About => "About Litube",
            AccountMenuAction::SignOut => "Sign out",
        }
    }

    pub fn tag(&self) -> &'static str {
        match self {
            AccountMenuAction::ViewChannel => "view",
            AccountMenuAction::SwitchAccount => "switch",
            AccountMenuAction::Settings => "settings",
            AccountMenuAction::About => "about",
            AccountMenuAction::SignOut => "signout",
        }
    }

    pub fn from_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "view" => AccountMenuAction::ViewChannel,
            "switch" => AccountMenuAction::SwitchAccount,
            "settings" => AccountMenuAction::Settings,
            "about" => AccountMenuAction::About,
            "signout" => AccountMenuAction::SignOut,
            _ => return None,
        })
    }

    pub fn all() -> [AccountMenuAction; 5] {
        [
            AccountMenuAction::ViewChannel,
            AccountMenuAction::SwitchAccount,
            AccountMenuAction::Settings,
            AccountMenuAction::About,
            AccountMenuAction::SignOut,
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccountItem {
    pub id: String,
    pub name: String,
    pub email: String,
    pub photo: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SignInUiState {
    Loading,
    Ready { user_code: String, verification_url: String },
    Completing,
    Success,
    Error { message: String },
}

pub const SIGN_IN_URL: &str = "https://m.youtube.com/signin?action_handle_signin=true&hl=en";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_actions_roundtrip() {
        for action in AccountMenuAction::all() {
            assert_eq!(AccountMenuAction::from_tag(action.tag()), Some(action));
            assert!(!action.label().is_empty());
        }
        assert_eq!(AccountMenuAction::from_tag("bogus"), None);
        assert_eq!(AccountMenuAction::SignOut.label(), "Sign out");
        assert!(SIGN_IN_URL.starts_with("https://m.youtube.com/signin"));
    }
}
