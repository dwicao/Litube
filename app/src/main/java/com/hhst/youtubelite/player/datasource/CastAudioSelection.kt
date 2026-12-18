package com.hhst.youtubelite.player.datasource

import com.hhst.youtubelite.NativeBridge
import com.hhst.youtubelite.extractor.Format

/**
 * Chromecast audio pick: keep the current identity when an AAC rendition of
 * it exists; otherwise any AAC (default receivers cannot decode Opus). Only
 * fall back to a non-AAC format when the pool has no AAC at all. The rules
 * live in Rust (`litube-player::selection::cast_select`); the shell's
 * [isAac] predicate arrives as per-format flags in one JNI call.
 */
object CastAudioSelection {

    fun select(
        audioOnly: List<Format>,
        preferredKey: String?,
        isAac: (Format) -> Boolean,
    ): Format? {
        val aacFlags = BooleanArray(audioOnly.size) { isAac(audioOnly[it]) }
        val index = NativeBridge.castSelectIndex(
            StreamSelection.rows(audioOnly), aacFlags, preferredKey,
        )
        if (index != null) return audioOnly.getOrNull(index)
        return audioOnly.firstOrNull { it.hasDashRanges }
    }
}
