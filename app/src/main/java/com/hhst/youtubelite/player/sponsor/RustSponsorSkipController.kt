package com.hhst.youtubelite.player.sponsor

import com.hhst.youtubelite.NativeBridge
import com.hhst.youtubelite.player.sponsor.SponsorBlockManager.Segment

/**
 * Rust-backed [SponsorSkipper]; the state machine lives in
 * `liblitube_android.so`. Segments are pushed to Rust whenever the list
 * identity changes, and ticks are gated on the boundary Rust returns, so
 * steady playback crosses JNI only at segment boundaries (plus polls while
 * the countdown card is visible). Process-wide singleton: the native handle
 * is created once and never destroyed, matching SponsorBlockManager's
 * process-scoped lifetime.
 */
class RustSponsorSkipController private constructor(private val handle: Long) : SponsorSkipper {

    override var countdownSec: Int? = null
        private set

    override var chipActive: Boolean = false
        private set

    override var chipIsHighlight: Boolean = false
        private set

    @Volatile private var loadedSegments: List<Segment>? = null
    @Volatile private var boundary: Long = -1L
    @Volatile private var due: Boolean = true

    override fun tick(posMs: Long, segments: List<Segment>, countdownEnabled: Boolean): Long? {
        ensureLoaded(segments)
        val result = runCatching { NativeBridge.nativeSponsorTick(handle, posMs, countdownEnabled) }.getOrNull()
        if (result == null || result.size < 5) {
            due = true
            return null
        }
        countdownSec = result[1].takeIf { it >= 0 }?.toInt()
        chipActive = result[2] != 0L
        chipIsHighlight = result[3] != 0L
        boundary = result[4]
        due = boundary < 0L
        return result[0].takeIf { it >= 0 }
    }

    override fun onUserSeek(posMs: Long, segments: List<Segment>) {
        ensureLoaded(segments)
        runCatching { NativeBridge.nativeSponsorOnUserSeek(handle, posMs) }
        countdownSec = null
        due = true
    }

    override fun cancelPending() {
        runCatching { NativeBridge.nativeSponsorCancelPending(handle) }
        countdownSec = null
        due = true
    }

    override fun skipPending(): Long? {
        val target = runCatching { NativeBridge.nativeSponsorSkipPending(handle) }.getOrNull()
        countdownSec = null
        due = true
        return target?.takeIf { it >= 0 }
    }

    override fun chipTarget(posMs: Long, segments: List<Segment>): Long? {
        ensureLoaded(segments)
        return runCatching { NativeBridge.nativeSponsorChipTarget(handle, posMs) }.getOrNull()?.takeIf { it >= 0 }
    }

    override fun dismissHighlightChip() {
        runCatching { NativeBridge.nativeSponsorDismissHighlight(handle) }
        chipActive = false
        chipIsHighlight = false
    }

    override fun reset() {
        runCatching { NativeBridge.nativeSponsorReset(handle) }
        countdownSec = null
        chipActive = false
        chipIsHighlight = false
        boundary = -1L
        due = true
        loadedSegments = null
    }

    override fun nextBoundaryMs(): Long = if (due) -1L else boundary

    override fun onSegmentsLoaded(segments: List<Segment>) {
        loadedSegments = null
        ensureLoaded(segments)
    }

    private fun ensureLoaded(segments: List<Segment>) {
        if (segments === loadedSegments) return
        runCatching {
            NativeBridge.nativeSponsorLoadSegments(
                handle,
                LongArray(segments.size) { segments[it].startMs },
                LongArray(segments.size) { segments[it].endMs },
                segments.map { it.category }.toTypedArray(),
            )
        }
        loadedSegments = segments
        due = true
    }

    companion object {
        @Volatile private var shared: RustSponsorSkipController? = null

        /** Shared instance when the native library loaded; null keeps the Kotlin controller. */
        fun createOrNull(): RustSponsorSkipController? {
            shared?.let { return it }
            if (!NativeBridge.load()) return null
            val handle = runCatching { NativeBridge.nativeSponsorCreate(SponsorSkipController.DEFAULT_COUNTDOWN_MS) }
                .getOrNull() ?: return null
            if (handle == 0L) return null
            return RustSponsorSkipController(handle).also { shared = it }
        }
    }
}
