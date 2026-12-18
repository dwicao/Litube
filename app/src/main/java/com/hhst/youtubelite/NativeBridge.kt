package com.hhst.youtubelite

/**
 * JNI bridge to the Rust core (`liblitube_android.so`, built by cargo-ndk in CI).
 * Every call degrades to the Kotlin implementation when the native library
 * is unavailable (host unit tests, unexpected ABI), so the shell never
 * hard-fails on a missing `.so`.
 */
object NativeBridge {

    @Volatile private var loaded = false

    fun load(): Boolean {
        if (!loaded) {
            loaded = runCatching { System.loadLibrary("litube_android") }.isSuccess
        }
        return loaded
    }

    fun version(): String = if (load()) runCatching { nativeVersion() }.getOrNull() ?: "unavailable" else "unavailable"

    fun videoId(input: String?): String? {
        if (input.isNullOrBlank() || !load()) return null
        return runCatching { nativeVideoId(input) }.getOrNull()?.takeIf { it.isNotBlank() }
    }

    fun startPositionMs(input: String?): Long? {
        if (input.isNullOrBlank() || !load()) return null
        return runCatching { nativeStartPositionMs(input) }.getOrNull()?.takeIf { it >= 0 }
    }

    /** Rust SponsorBlock response rows ("startMs<TAB>endMs<TAB>category"), or null to use the Kotlin parser. */
    fun sponsorParseRows(text: String, videoId: String): Array<String>? =
        if (load()) runCatching { nativeSponsorParse(text, videoId) }.getOrNull() else null

    /** Enabled SponsorBlock category names for a preference mask, or null for the Kotlin mapping. */
    fun sponsorCategoryNames(mask: Int): List<String>? =
        if (load()) runCatching { nativeSponsorCategoryNames(mask).toList() }.getOrNull() else null

    /**
     * Rust session-config scalar fields (8 positional strings, see
     * `nativeSessionFields`), or null when native parsing is unavailable;
     * callers then use the tolerant Kotlin accessors, which are identical.
     */
    fun sessionFields(configJson: String): Array<String>? =
        if (load()) runCatching { nativeSessionFields(configJson) }.getOrNull()
            ?.takeIf { it.size == 8 } else null

    /** Canonical StreamClient enum name from Rust's table, or null for the Kotlin lookup. */
    fun streamClientByName(name: String): String? =
        if (load()) runCatching { nativeStreamClientByName(name) }.getOrNull()
            ?.takeIf { it.isNotBlank() } else null

    /** True when the Rust adaptive client order recorded the refusal. */
    fun noteMediaForbidden(videoId: String, identity: String, clientName: String, nowMs: Long): Boolean =
        load() && runCatching { nativeMediaForbidden(videoId, identity, clientName, nowMs) }.getOrDefault(false)

    /** Enum names deferred by the Rust adaptive order, or null when native is absent. */
    fun refusedClientNames(videoId: String, identity: String, nowMs: Long): List<String>? =
        if (load()) runCatching { nativeRefusedClientNames(videoId, identity, nowMs).toList() }.getOrNull() else null

    @JvmStatic external fun nativeVersion(): String

    @JvmStatic external fun nativeVideoId(input: String): String

    @JvmStatic external fun nativeStartPositionMs(input: String): Long

    /** Rust `ContentLink` kind ("video", "playlist", ...) or null when unparseable. */
    fun contentLinkKind(url: String?): String? {
        if (url.isNullOrBlank() || !load()) return null
        return runCatching { nativeContentLinkKind(url) }.getOrNull()?.takeIf { it.isNotBlank() }
    }

    /**
     * Rust hide-shorts feed mask (one visible flag per item), or null when
     * the native library is unavailable or the shapes disagree; callers
     * then apply the Kotlin predicate, which is identical.
     */
    fun shortsFeedMask(shelfFlags: BooleanArray, shortFlags: BooleanArray, hideShorts: Boolean): BooleanArray? {
        if (shelfFlags.size != shortFlags.size || !load()) return null
        val mask = runCatching { nativeShortsFeedMask(shelfFlags, shortFlags, hideShorts) }.getOrNull() ?: return null
        return mask.takeIf { it.size == shelfFlags.size }
    }

    /** Rust hide-shorts destination visibility; Kotlin fallback is identical. */
    fun destinationVisible(kind: String, hideShorts: Boolean): Boolean =
        if (load()) runCatching { nativeDestinationVisible(kind, hideShorts) }.getOrNull()
            ?: !(hideShorts && kind == "shorts")
        else !(hideShorts && kind == "shorts")

    @JvmStatic external fun nativeContentLinkKind(input: String): String

    @JvmStatic external fun nativeShortsFeedMask(
        shelfFlags: BooleanArray,
        shortFlags: BooleanArray,
        hideShorts: Boolean,
    ): BooleanArray

    @JvmStatic external fun nativeDestinationVisible(kind: String, hideShorts: Boolean): Boolean

    @JvmStatic external fun nativeSponsorCreate(countdownMs: Long): Long

    @JvmStatic external fun nativeSponsorLoadSegments(
        handle: Long,
        starts: LongArray,
        ends: LongArray,
        categories: Array<String>,
    )

    @JvmStatic external fun nativeSponsorParse(text: String, videoId: String): Array<String>?

    @JvmStatic external fun nativeSponsorCategoryNames(mask: Int): Array<String>

    @JvmStatic external fun nativeSponsorTick(handle: Long, posMs: Long, countdownEnabled: Boolean): LongArray

    @JvmStatic external fun nativeSponsorOnUserSeek(handle: Long, posMs: Long)

    @JvmStatic external fun nativeSponsorCancelPending(handle: Long)

    @JvmStatic external fun nativeSponsorSkipPending(handle: Long): Long

    @JvmStatic external fun nativeSponsorChipTarget(handle: Long, posMs: Long): Long

    @JvmStatic external fun nativeSponsorDismissHighlight(handle: Long)

    @JvmStatic external fun nativeSponsorReset(handle: Long)

    @JvmStatic external fun nativeSponsorDestroy(handle: Long)

    @JvmStatic external fun nativeSessionFields(configJson: String): Array<String>

    @JvmStatic external fun nativeStreamClientByName(name: String): String

    @JvmStatic external fun nativeMediaForbidden(
        videoId: String,
        identity: String,
        clientName: String,
        nowMs: Long,
    ): Boolean

    @JvmStatic external fun nativeRefusedClientNames(
        videoId: String,
        identity: String,
        nowMs: Long,
    ): Array<String>
}
