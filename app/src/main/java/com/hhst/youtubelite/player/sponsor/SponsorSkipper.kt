package com.hhst.youtubelite.player.sponsor

import com.hhst.youtubelite.player.sponsor.SponsorBlockManager.Segment

/** Skip-decision surface used by PlaybackEngine; the Kotlin controller and the Rust-backed one share it. */
interface SponsorSkipper {
    /** Whole seconds left on the pre-skip countdown; null hides the card. */
    val countdownSec: Int?

    /** True while position sits inside a segment that will not auto-skip. */
    val chipActive: Boolean

    /** True when [chipActive] is a highlight point (chip jumps TO it). */
    val chipIsHighlight: Boolean

    /** Advances state by [posMs]; returns seek target when skip should fire, else null. */
    fun tick(posMs: Long, segments: List<Segment>, countdownEnabled: Boolean): Long?

    /** A deliberate seek: landing inside a segment opts out of skipping it. */
    fun onUserSeek(posMs: Long, segments: List<Segment>)

    /** User pressed "cancel" on the pre-skip card: suppress that segment. */
    fun cancelPending()

    fun skipPending(): Long?

    /** Manual chip target: highlight point, or segment end at [posMs]. */
    fun chipTarget(posMs: Long, segments: List<Segment>): Long?

    /** Highlight chip tapped: retire that point for the rest of the video. */
    fun dismissHighlightChip()

    /** New video: drop suppression state from the previous one. */
    fun reset()

    /** Next position that must re-tick, or -1 to tick on the next poll. */
    fun nextBoundaryMs(): Long

    /** Fresh segments arrived; implementations re-arm their boundary. */
    fun onSegmentsLoaded(segments: List<Segment>) {}
}
