//! Portable per-domain logic ported from the Kotlin feature packages.
//! Each module mirrors the pure decision logic of its Kotlin counterpart
//! (models, parsers, layout math, selection rules); Compose screens,
//! Activities, ViewModels bound to Android APIs, and services stay in the
//! Kotlin shell, which supplies platform data into these functions.

pub mod account;
pub mod channel;
pub mod comments;
pub mod data_media;
pub mod dearrow;
pub mod explore;
pub mod extension;
pub mod gallery;
pub mod home;
pub mod library;
pub mod navigation;
pub mod playlist;
pub mod post;
pub mod saves;
pub mod search;
pub mod settings;
pub mod share;
pub mod shorts;
pub mod stable_version;
pub mod subscriptions;
pub mod watch;
