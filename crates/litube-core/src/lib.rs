//! Portable core utilities ported from the Kotlin `core` package:
//! markup escaping ([`markup`]), the host allowlist ([`url_policy`]) and
//! page classification ([`page_kind`]).

pub mod artwork;
pub mod browser_user_agent;
pub mod continuation;
pub mod markup;
pub mod page_kind;
pub mod pip;
pub mod url_policy;

/// YouTube's first-party domain; single source for host checks.
pub const YOUTUBE_DOMAIN: &str = "youtube.com";
pub const PAGE_HOME: &str = "home";
pub const PAGE_SHORTS: &str = "shorts";
pub const PAGE_WATCH: &str = "watch";
pub const PAGE_SUBSCRIPTIONS: &str = "subscriptions";
pub const PAGE_LIBRARY: &str = "library";
