//! Downloader core logic ported from the Kotlin `downloader/core` package:
//! task/asset models ([`model`]), the phase/status state machine
//! ([`state_machine`]), share-intent parsing ([`share`]) and the MP4/M4A
//! mux combo matrix ([`media_combo`]). Android-bound work (WorkManager,
//! notifications, SAF) stays in the Kotlin shell behind the same ports.

pub mod media_combo;
pub mod model;
pub mod share;
pub mod state_machine;
