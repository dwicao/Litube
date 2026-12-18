//! Extractor primitives ported from the Kotlin `extractor` package:
//! video-ID and start-time parsing ([`video_id`]), the serializable format
//! models ([`model`]) and the TTL layered cache ([`cache`]).

pub mod adaptive_client;
pub mod cache;
pub mod cookie_identity;
pub mod media_plan;
pub mod media_window;
pub mod model;
pub mod parse_config;
pub mod read_retry;
pub mod session_config;
pub mod video_id;
