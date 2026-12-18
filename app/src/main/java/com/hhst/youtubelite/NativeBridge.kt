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

    // --- Format selection (StreamSelection rows; null = Kotlin fallback) ---

    fun codecPriority(codec: String?): Int? =
        if (load()) runCatching { nativeCodecPriority(codec.orEmpty()) }.getOrNull() else null

    fun parseHeight(quality: String): Int? =
        if (load()) runCatching { nativeParseHeight(quality) }.getOrNull() else null

    fun parseFps(quality: String): Int? =
        if (load()) runCatching { nativeParseFps(quality) }.getOrNull() else null

    fun streamingClient(url: String): String? =
        if (load()) runCatching { nativeStreamingClient(url) }.getOrNull()
            ?.takeIf { it.isNotEmpty() } else null

    fun hasPoTokenUrl(url: String): Boolean? =
        if (load()) runCatching { nativeHasPoTokenUrl(url) }.getOrNull() else null

    fun isBetterRow(aRow: String, bRow: String): Boolean? =
        if (load()) runCatching { nativeIsBetterRow(aRow, bRow) }.getOrNull() else null

    fun selectVideoIndex(rows: Array<String>, preferredQuality: String?): Int? =
        if (load()) runCatching { nativeSelectVideoIndex(rows, preferredQuality.orEmpty()) }
            .getOrNull()?.takeIf { it >= 0 } else null

    fun selectVideoQualityIndex(heights: IntArray, fpss: IntArray, preferredQuality: String?): Int? =
        if (load()) runCatching {
            nativeSelectVideoQualityIndex(heights, fpss, preferredQuality.orEmpty())
        }.getOrNull()?.takeIf { it >= 0 } else null

    fun audioCandidateIndexes(rows: Array<String>, preferredKey: String?): IntArray? =
        if (load()) runCatching { nativeAudioCandidateIndexes(rows, preferredKey.orEmpty()) }
            .getOrNull() else null

    fun selectAudioIndex(rows: Array<String>, preferredKey: String?): Int? =
        if (load()) runCatching { nativeSelectAudioIndex(rows, preferredKey.orEmpty()) }
            .getOrNull()?.takeIf { it >= 0 } else null

    fun filterBestIndexes(rows: Array<String>): IntArray? =
        if (load()) runCatching { nativeFilterBestIndexes(rows) }.getOrNull() else null

    fun preferPlayableIndexes(
        rows: Array<String>, decodable: BooleanArray, allowAndroidVr: Boolean,
    ): IntArray? =
        if (load()) runCatching { nativePreferPlayableIndexes(rows, decodable, allowAndroidVr) }
            .getOrNull() else null

    fun castSelectIndex(rows: Array<String>, isAac: BooleanArray, preferredKey: String?): Int? =
        if (load()) runCatching { nativeCastSelectIndex(rows, isAac, preferredKey.orEmpty()) }
            .getOrNull()?.takeIf { it >= 0 } else null

    fun subtitleKey(language: String, autoGenerated: Boolean): String? =
        if (load()) runCatching { nativeSubtitleKey(language, autoGenerated) }.getOrNull() else null

    fun subtitleLanguageOf(trackKey: String): String? =
        if (load()) runCatching { nativeSubtitleLanguageOf(trackKey) }.getOrNull() else null

    /** 1 = auto, 0 = manual, -1 = no kind suffix; null only when native is absent. */
    fun subtitleAutoGenerated(trackKey: String): Int? =
        if (load()) runCatching { nativeSubtitleAutoGenerated(trackKey) }.getOrNull() else null

    fun subtitleSelectIndex(languages: Array<String>, autos: BooleanArray, trackKey: String?): Int? =
        if (load()) runCatching { nativeSubtitleSelectIndex(languages, autos, trackKey.orEmpty()) }
            .getOrNull()?.takeIf { it >= 0 } else null

    fun subtitleMigrate(preferred: String, languages: Array<String>, autos: BooleanArray): String? =
        if (load()) runCatching { nativeSubtitleMigrate(preferred, languages, autos) }
            .getOrNull()?.takeIf { it.isNotEmpty() } else null

    // --- Downloader pure objects (ordinals match the Kotlin enums) ---

    fun acceptBackground(
        generation: Long, taskGeneration: Long, userCancelled: Boolean, userPaused: Boolean,
        statusOrdinal: Int, phaseOrdinal: Int, completionOrdinal: Int, incomingOrdinal: Int,
    ): Int? =
        if (load()) runCatching {
            nativeAcceptBackground(
                generation, taskGeneration, userCancelled, userPaused,
                statusOrdinal, phaseOrdinal, completionOrdinal, incomingOrdinal,
            )
        }.getOrNull() else null

    fun completionOf(published: BooleanArray): Int? =
        if (load()) runCatching { nativeCompletionOf(published) }.getOrNull() else null

    fun fullyDownloaded(published: BooleanArray): Boolean? =
        if (load()) runCatching { nativeFullyDownloaded(published) }.getOrNull() else null

    fun fileAvailability(published: BooleanArray, availabilityOrdinals: IntArray): Int? =
        if (load()) runCatching { nativeFileAvailability(published, availabilityOrdinals) }
            .getOrNull() else null

    fun rollupPhase(published: BooleanArray, failed: BooleanArray, currentOrdinal: Int): Int? =
        if (load()) runCatching { nativeRollupPhase(published, failed, currentOrdinal) }
            .getOrNull() else null

    fun rollupStatus(
        published: BooleanArray, failed: BooleanArray,
        userCancelled: Boolean, userPaused: Boolean, taskStatusOrdinal: Int,
    ): Int? =
        if (load()) runCatching {
            nativeRollupStatus(published, failed, userCancelled, userPaused, taskStatusOrdinal)
        }.getOrNull() else null

    /** [completed, failed, cancelled, skipped, running, queued, paused, total] */
    fun batchStats(
        skipped: BooleanArray, userCancelled: BooleanArray, userPaused: BooleanArray,
        statusOrdinals: IntArray, phaseOrdinals: IntArray, completionOrdinals: IntArray,
    ): IntArray? =
        if (load()) runCatching {
            nativeBatchStats(
                skipped, userCancelled, userPaused,
                statusOrdinals, phaseOrdinals, completionOrdinals,
            )
        }.getOrNull()?.takeIf { it.size == 8 } else null

    fun mediaComboRows(provenAvcAac: Boolean, provenAacM4a: Boolean): Array<String>? =
        if (load()) runCatching { nativeMediaComboMatrix(provenAvcAac, provenAacM4a) }
            .getOrNull() else null

    /** [kind, url, videoId|listId, dedupeKey] ("video"/"playlist"), or null. */
    fun shareParse(action: String?, extraText: String?, dataString: String?): Array<String>? =
        if (load()) runCatching {
            nativeShareParse(action.orEmpty(), extraText.orEmpty(), dataString.orEmpty())
        }.getOrNull()?.takeIf { it.size == 4 } else null

    fun shareExtractUrl(candidate: String?): String? =
        if (load()) runCatching { nativeShareExtractUrl(candidate.orEmpty()) }
            .getOrNull()?.takeIf { it.isNotEmpty() } else null

    fun sharePlaylistId(url: String?): String? =
        if (load()) runCatching { nativeSharePlaylistId(url.orEmpty()) }
            .getOrNull()?.takeIf { it.isNotEmpty() } else null

    fun shareIsPlaylistOnly(url: String?): Boolean? =
        if (load()) runCatching { nativeShareIsPlaylistOnly(url.orEmpty()) }.getOrNull() else null

    fun shareSamePlaylist(a: String?, b: String?): Boolean? =
        if (load()) runCatching { nativeShareSamePlaylist(a.orEmpty(), b.orEmpty()) }
            .getOrNull() else null

    fun shareOnceConsume(key: String, nowMs: Long): Boolean? =
        if (load()) runCatching { nativeShareOnceConsume(key, nowMs) }.getOrNull() else null

    fun shareOnceReset() {
        if (load()) runCatching { nativeShareOnceReset() }
    }

    @JvmStatic external fun nativeCodecPriority(codec: String): Int

    @JvmStatic external fun nativeParseHeight(quality: String): Int

    @JvmStatic external fun nativeParseFps(quality: String): Int

    @JvmStatic external fun nativeStreamingClient(url: String): String

    @JvmStatic external fun nativeHasPoTokenUrl(url: String): Boolean

    @JvmStatic external fun nativeIsBetterRow(aRow: String, bRow: String): Boolean

    @JvmStatic external fun nativeSelectVideoIndex(rows: Array<String>, preferredQuality: String): Int

    @JvmStatic external fun nativeSelectVideoQualityIndex(
        heights: IntArray, fpss: IntArray, preferredQuality: String,
    ): Int

    @JvmStatic external fun nativeAudioCandidateIndexes(
        rows: Array<String>, preferredKey: String,
    ): IntArray

    @JvmStatic external fun nativeSelectAudioIndex(rows: Array<String>, preferredKey: String): Int

    @JvmStatic external fun nativeFilterBestIndexes(rows: Array<String>): IntArray

    @JvmStatic external fun nativePreferPlayableIndexes(
        rows: Array<String>, decodable: BooleanArray, allowAndroidVr: Boolean,
    ): IntArray

    @JvmStatic external fun nativeCastSelectIndex(
        rows: Array<String>, isAac: BooleanArray, preferredKey: String,
    ): Int

    @JvmStatic external fun nativeSubtitleKey(language: String, autoGenerated: Boolean): String

    @JvmStatic external fun nativeSubtitleLanguageOf(trackKey: String): String

    @JvmStatic external fun nativeSubtitleAutoGenerated(trackKey: String): Int

    @JvmStatic external fun nativeSubtitleSelectIndex(
        languages: Array<String>, autos: BooleanArray, trackKey: String,
    ): Int

    @JvmStatic external fun nativeSubtitleMigrate(
        preferred: String, languages: Array<String>, autos: BooleanArray,
    ): String

    @JvmStatic external fun nativeAcceptBackground(
        generation: Long, taskGeneration: Long, userCancelled: Boolean, userPaused: Boolean,
        statusOrdinal: Int, phaseOrdinal: Int, completionOrdinal: Int, incomingOrdinal: Int,
    ): Int

    @JvmStatic external fun nativeCompletionOf(published: BooleanArray): Int

    @JvmStatic external fun nativeFullyDownloaded(published: BooleanArray): Boolean

    @JvmStatic external fun nativeFileAvailability(
        published: BooleanArray, availabilityOrdinals: IntArray,
    ): Int

    @JvmStatic external fun nativeRollupPhase(
        published: BooleanArray, failed: BooleanArray, currentOrdinal: Int,
    ): Int

    @JvmStatic external fun nativeRollupStatus(
        published: BooleanArray, failed: BooleanArray,
        userCancelled: Boolean, userPaused: Boolean, taskStatusOrdinal: Int,
    ): Int

    @JvmStatic external fun nativeBatchStats(
        skipped: BooleanArray, userCancelled: BooleanArray, userPaused: BooleanArray,
        statusOrdinals: IntArray, phaseOrdinals: IntArray, completionOrdinals: IntArray,
    ): IntArray

    @JvmStatic external fun nativeMediaComboMatrix(
        provenAvcAac: Boolean, provenAacM4a: Boolean,
    ): Array<String>

    @JvmStatic external fun nativeShareParse(
        action: String, extraText: String, dataString: String,
    ): Array<String>

    @JvmStatic external fun nativeShareExtractUrl(candidate: String): String

    @JvmStatic external fun nativeSharePlaylistId(url: String): String

    @JvmStatic external fun nativeShareIsPlaylistOnly(url: String): Boolean

    @JvmStatic external fun nativeShareSamePlaylist(a: String, b: String): Boolean

    @JvmStatic external fun nativeShareOnceConsume(key: String, nowMs: Long): Boolean

    @JvmStatic external fun nativeShareOnceReset()
}
