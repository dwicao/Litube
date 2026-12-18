//! Extractor primitives ported from the Kotlin `extractor` package:
//! video-ID and start-time parsing ([`video_id`]), the serializable format
//! models ([`model`]) and the TTL layered cache ([`cache`]).

pub mod cache;
pub mod model;
pub mod video_id;
