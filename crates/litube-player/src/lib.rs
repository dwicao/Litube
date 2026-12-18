//! Player policy ported from the Kotlin `player/datasource` package:
//! audio-track identity ([`audio_track`]) and video/audio stream selection
//! ([`selection`]). MediaCodec capability checks stay in the Kotlin shell;
//! [`selection::prefer_playable`] takes that predicate as a parameter.

pub mod audio_track;
pub mod claim;
pub mod dash;
pub mod queue;
pub mod selection;
pub mod sponsor;
pub mod subtitle_selection;
