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

    // --- Phase W wiring (null = native absent, run the Kotlin fallback) ---

    internal fun escapeRowField(value: String): String =
        value.replace("%", "%25").replace("\t", "%09").replace("\n", "%0A")

    internal fun unescapeRowField(value: String): String {
        val out = StringBuilder(value.length)
        var index = 0
        while (index < value.length) {
            if (value[index] == '%' && index + 2 < value.length) {
                when (value.substring(index + 1, index + 3)) {
                    "25" -> { out.append('%'); index += 3; continue }
                    "09" -> { out.append('\t'); index += 3; continue }
                    "0A", "0a" -> { out.append('\n'); index += 3; continue }
                }
            }
            out.append(value[index]); index++
        }
        return out.toString()
    }

    fun downloadConfigFingerprint(
        videoId: String,
        config: com.hhst.youtubelite.downloader.core.DownloadConfig,
    ): String? =
        if (load()) runCatching {
            nativeDownloadConfigFingerprint(
                videoId, config.videoQuality.orEmpty(), config.audioOnly,
                config.audioTrack.orEmpty(), config.includeSubtitle,
                config.subtitleLanguage.orEmpty(), config.includeCover,
                config.fileNameTemplate.orEmpty(), config.attachmentsOnly,
                config.audioBitrate != null, (config.audioBitrate ?: 0).toLong(),
            )
        }.getOrNull() else null

    /** [kind, value]: kind 0 = accepted, 1 = TooManyItems, 2 = TooLarge. */
    fun snapshotValidate(
        snapshot: com.hhst.youtubelite.downloader.core.BatchSnapshot,
        payloadBytes: Int?,
    ): LongArray? {
        if (!load()) return null
        fun configFields(c: com.hhst.youtubelite.downloader.core.DownloadConfig): Array<Any> = arrayOf(
            escapeRowField(c.videoQuality.orEmpty()), c.audioOnly,
            escapeRowField(c.audioTrack.orEmpty()), c.includeSubtitle,
            escapeRowField(c.subtitleLanguage.orEmpty()), c.includeCover,
            escapeRowField(c.fileNameTemplate.orEmpty()), c.attachmentsOnly,
            c.audioBitrate != null, (c.audioBitrate ?: 0).toLong(),
        )
        val rows = snapshot.items.map { request ->
            val fields = mutableListOf(
                escapeRowField(request.videoId), escapeRowField(request.title),
                if (request.author != null) "1" else "0", escapeRowField(request.author.orEmpty()),
                if (request.thumbnailUrl != null) "1" else "0", escapeRowField(request.thumbnailUrl.orEmpty()),
            )
            configFields(request.config).map { if (it is Boolean) (if (it) "1" else "0") else it.toString() }
                .let { fields.addAll(it) }
            fields.joinToString("\t")
        }.toTypedArray()
        val cfg = configFields(snapshot.config)
        return runCatching {
            nativeSnapshotValidate(
                snapshot.name, snapshot.source.name,
                cfg[0] as String, cfg[1] as Boolean, cfg[2] as String, cfg[3] as Boolean,
                cfg[4] as String, cfg[5] as Boolean, cfg[6] as String, cfg[7] as Boolean,
                cfg[8] as Boolean, cfg[9] as Long, rows,
                payloadBytes != null, (payloadBytes ?: 0).toLong(),
            )
        }.getOrNull()?.takeIf { it.size == 2 }
    }

    fun backoffMs(attempt: Int): Long? =
        if (load()) runCatching { nativeBackoffMs(attempt) }.getOrNull() else null

    fun stableIsDevelopment(version: String): Boolean? =
        if (load()) runCatching { nativeStableIsDevelopment(version) }.getOrNull() else null

    fun stableIsNewer(current: String, latest: String): Boolean? =
        if (load()) runCatching { nativeStableIsNewer(current, latest) }.getOrNull() else null

    fun anonymousVisitorCookie(headers: String, stored: String?): String? =
        if (load()) runCatching { nativeAnonymousVisitorCookie(headers, stored.orEmpty()) }
            .getOrNull()?.takeIf { it.isNotEmpty() } else null

    fun recommendationEndpoint(videoId: String): Pair<String, String>? =
        if (load()) runCatching { nativeRecommendationEndpoint(videoId) }.getOrNull()
            ?.takeIf { it.size == 2 }?.let { it[0] to it[1] } else null

    fun resumePositionMs(seconds: Long): Long? =
        if (load()) runCatching { nativeResumePositionMs(seconds) }.getOrNull()
            ?.takeIf { it >= 0 } else null

    fun voteFor(rating: Int, previous: Int): String? =
        if (load()) runCatching { nativeVoteFor(rating, previous) }.getOrNull() else null

    fun ratingExpectedState(rating: Int): String? =
        if (load()) runCatching { nativeRatingExpectedState(rating) }.getOrNull() else null

    fun ratingRecognized(state: String): Boolean? =
        if (load()) runCatching { nativeRatingRecognized(state) }.getOrNull() else null

    /** Native key ("" = no target); null only when native is absent. */
    fun liveChatKey(
        hasVideo: Boolean, videoLive: Boolean, chatKey: String?,
        playerLive: Boolean, commentsOpen: Boolean, searchOpen: Boolean,
        fullscreen: Boolean, pip: Boolean,
    ): String? =
        if (load()) runCatching {
            nativeLiveChatKey(
                hasVideo, videoLive, chatKey.orEmpty(), playerLive, commentsOpen,
                searchOpen, fullscreen, pip,
            )
        }.getOrNull() else null

    fun safeCommentUrl(value: String): String? =
        if (load()) runCatching { nativeSafeCommentUrl(value) }.getOrNull()
            ?.takeIf { it.isNotEmpty() } else null

    fun commentTimestamp(value: String): Long? =
        if (load()) runCatching { nativeCommentTimestamp(value) }.getOrNull()
            ?.takeIf { it >= 0 } else null

    fun adjustedCommentCount(value: String, delta: Int): String? =
        if (load()) runCatching { nativeAdjustedCommentCount(value, delta) }.getOrNull() else null

    fun commentTextRuns(
        body: String,
        runs: List<com.hhst.youtubelite.comments.domain.CommentTextRun>,
        videoId: String?,
    ): List<com.hhst.youtubelite.comments.domain.CommentTextRun>? {
        if (!load()) return null
        fun row(run: com.hhst.youtubelite.comments.domain.CommentTextRun): String {
            val link = run.link
            val kind = when (link) {
                is com.hhst.youtubelite.comments.domain.CommentLink.Video -> "1"
                is com.hhst.youtubelite.comments.domain.CommentLink.Channel -> "2"
                is com.hhst.youtubelite.comments.domain.CommentLink.External -> "3"
                null -> "0"
            }
            val id = when (link) {
                is com.hhst.youtubelite.comments.domain.CommentLink.Video -> link.id
                is com.hhst.youtubelite.comments.domain.CommentLink.Channel -> link.id
                else -> ""
            }
            val url = (link as? com.hhst.youtubelite.comments.domain.CommentLink.External)?.url.orEmpty()
            val seconds = (link as? com.hhst.youtubelite.comments.domain.CommentLink.Video)?.seconds?.toString().orEmpty()
            return listOf(
                escapeRowField(run.text), kind, escapeRowField(id), escapeRowField(url), seconds,
                if (run.bold) "1" else "0", if (run.italic) "1" else "0",
                if (run.strikethrough) "1" else "0",
            ).joinToString("\t")
        }
        val rows = runCatching {
            nativeCommentTextRuns(body, runs.map(::row).toTypedArray(), videoId.orEmpty())
        }.getOrNull() ?: return null
        return rows.map { text ->
            val f = text.split("\t")
            fun get(index: Int) = f.getOrElse(index) { "" }
            val link = when (get(1)) {
                "1" -> com.hhst.youtubelite.comments.domain.CommentLink.Video(
                    unescapeRowField(get(2)), get(4).toLongOrNull())
                "2" -> com.hhst.youtubelite.comments.domain.CommentLink.Channel(unescapeRowField(get(2)))
                "3" -> com.hhst.youtubelite.comments.domain.CommentLink.External(unescapeRowField(get(3)))
                else -> null
            }
            com.hhst.youtubelite.comments.domain.CommentTextRun(
                unescapeRowField(get(0)), link, get(5) == "1", get(6) == "1", get(7) == "1")
        }
    }

    fun commentSeekPosition(
        link: com.hhst.youtubelite.comments.domain.CommentLink,
        currentId: String?, durationMs: Long, live: Boolean,
    ): Long? {
        if (!load()) return null
        val (kind, id, url, seconds) = when (link) {
            is com.hhst.youtubelite.comments.domain.CommentLink.Video ->
                Quad(1, link.id, "", link.seconds)
            is com.hhst.youtubelite.comments.domain.CommentLink.Channel ->
                Quad(2, link.id, "", null)
            is com.hhst.youtubelite.comments.domain.CommentLink.External ->
                Quad(3, "", link.url, null)
        }
        return runCatching {
            nativeCommentSeekPosition(kind, id, url, seconds != null, seconds ?: 0L,
                currentId.orEmpty(), durationMs, live)
        }.getOrNull()?.takeIf { it >= 0 }
    }

    fun commentLinkUrl(link: com.hhst.youtubelite.comments.domain.CommentLink): String? {
        if (!load()) return null
        val (kind, id, url, seconds) = when (link) {
            is com.hhst.youtubelite.comments.domain.CommentLink.Video ->
                Quad(1, link.id, "", link.seconds)
            is com.hhst.youtubelite.comments.domain.CommentLink.Channel ->
                Quad(2, link.id, "", null)
            is com.hhst.youtubelite.comments.domain.CommentLink.External ->
                Quad(3, "", link.url, null)
        }
        return runCatching {
            nativeCommentLinkUrl(kind, id, url, seconds != null, seconds ?: 0L)
        }.getOrNull()?.takeIf { it.isNotEmpty() }
    }

    private data class Quad(val kind: Int, val id: String, val url: String, val seconds: Long?)

    fun galleryAllowed(url: String): Boolean? =
        if (load()) runCatching { nativeGalleryAllowed(url) }.getOrNull() else null

    fun galleryEvictionPlan(
        names: Array<String>, mtimes: LongArray, lengths: LongArray, nowMs: Long,
    ): List<String>? =
        if (load()) runCatching { nativeGalleryEvictionPlan(names, mtimes, lengths, nowMs).toList() }
            .getOrNull() else null

    fun gallerySampleSize(width: Int, height: Int): Int? =
        if (load()) runCatching { nativeGallerySampleSize(width, height) }.getOrNull() else null

    fun thumbnailHostAllowed(url: String): Boolean? =
        if (load()) runCatching { nativeThumbnailHostAllowed(url) }.getOrNull() else null

    fun deArrowThumbnailUrl(videoId: String, thumbTime: Double?): String? =
        if (load()) runCatching {
            nativeDeArrowThumbnailUrl(videoId, thumbTime != null, thumbTime ?: 0.0)
        }.getOrNull()?.takeIf { it.isNotEmpty() } else null

    fun deArrowDisplayTitle(replaced: String?, original: String): String? =
        if (load()) runCatching {
            nativeDeArrowDisplayTitle(replaced != null, replaced.orEmpty(), original)
        }.getOrNull() else null

    fun deArrowDisplayArtwork(replaced: String?, original: String): String? =
        if (load()) runCatching {
            nativeDeArrowDisplayArtwork(replaced != null, replaced.orEmpty(), original)
        }.getOrNull() else null

    fun shareVideoUrl(videoId: String): String? =
        if (load()) runCatching { nativeShareVideoUrl(videoId) }.getOrNull()
            ?.takeIf { it.isNotEmpty() } else null

    fun sharePlaylistUrl(playlistId: String): String? =
        if (load()) runCatching { nativeSharePlaylistUrl(playlistId) }.getOrNull()
            ?.takeIf { it.isNotEmpty() } else null

    fun shareChannelUrl(channelId: String): String? =
        if (load()) runCatching { nativeShareChannelUrl(channelId) }.getOrNull()
            ?.takeIf { it.isNotEmpty() } else null

    fun watchPut(provisional: com.hhst.youtubelite.watch.domain.WatchProvisional) {
        if (load()) runCatching {
            nativeWatchPut(
                provisional.videoId, provisional.title, provisional.channel,
                provisional.channelId, provisional.avatar != null, provisional.avatar.orEmpty(),
                provisional.artwork, provisional.views, provisional.age, provisional.duration,
                provisional.live, provisional.progress != null, provisional.progress ?: 0f,
            )
        }
    }

    fun watchConsume(videoId: String): com.hhst.youtubelite.watch.domain.WatchProvisional? {
        if (!load()) return null
        val rows = runCatching { nativeWatchConsume(videoId) }.getOrNull()
            ?.takeIf { it.isNotEmpty() } ?: return null
        val f = rows[0].split("\t")
        fun get(index: Int) = f.getOrElse(index) { "" }
        return com.hhst.youtubelite.watch.domain.WatchProvisional(
            videoId = unescapeRowField(get(0)),
            title = unescapeRowField(get(1)),
            channel = unescapeRowField(get(2)),
            channelId = unescapeRowField(get(3)),
            avatar = if (get(4) == "1") unescapeRowField(get(5)) else null,
            artwork = unescapeRowField(get(6)),
            views = unescapeRowField(get(7)),
            age = unescapeRowField(get(8)),
            duration = unescapeRowField(get(9)),
            live = get(10) == "1",
            progress = if (get(11) == "1") get(12).toFloatOrNull() else null,
        )
    }

    fun automaticPagingPaused(emptyAutoLoads: Int): Boolean? =
        if (load()) runCatching { nativeAutomaticPagingPaused(emptyAutoLoads) }.getOrNull() else null

    fun enumerationCapped(loaded: Int): Boolean? =
        if (load()) runCatching { nativeEnumerationCapped(loaded) }.getOrNull() else null

    fun searchMerge(
        self: com.hhst.youtubelite.search.domain.SearchResult,
        other: com.hhst.youtubelite.search.domain.SearchResult,
    ): com.hhst.youtubelite.search.domain.SearchResult? {
        if (!load()) return null
        val merged = runCatching {
            nativeSearchMerge(
                self.title, self.channel, self.channelId, self.views, self.age,
                self.duration, self.artwork, self.avatar != null, self.avatar.orEmpty(),
                other.title, other.channel, other.channelId, other.views, other.age,
                other.duration, other.artwork, other.avatar != null, other.avatar.orEmpty(),
            )
        }.getOrNull()?.takeIf { it.size == 9 } ?: return null
        return self.copy(
            title = merged[0], channel = merged[1], channelId = merged[2], views = merged[3],
            age = merged[4], duration = merged[5], artwork = merged[6],
            avatar = if (merged[7] == "1") merged[8] else null,
        )
    }

    fun homeMerge(
        self: com.hhst.youtubelite.home.domain.FeedItem.Video,
        other: com.hhst.youtubelite.home.domain.FeedItem.Video,
    ): com.hhst.youtubelite.home.domain.FeedItem.Video? {
        if (!load()) return null
        val merged = runCatching {
            nativeHomeMerge(
                self.title, self.author, self.metadata, self.artwork, self.duration,
                self.channelId, self.age != null, self.age.orEmpty(),
                self.avatar != null, self.avatar.orEmpty(),
                other.title, other.author, other.metadata, other.artwork, other.duration,
                other.channelId, other.age != null, other.age.orEmpty(),
                other.avatar != null, other.avatar.orEmpty(),
            )
        }.getOrNull()?.takeIf { it.size == 10 } ?: return null
        return self.copy(
            title = merged[0], author = merged[1], metadata = merged[2], artwork = merged[3],
            duration = merged[4], channelId = merged[5],
            age = if (merged[6] == "1") merged[7] else null,
            avatar = if (merged[8] == "1") merged[9] else null,
        )
    }

    fun shortsEntryUsable(
        generation: Long, identity: Long, startedMs: Long, nowMs: Long, cancelled: Boolean,
    ): Boolean? =
        if (load()) runCatching {
            nativeShortsEntryUsable(generation, identity, startedMs, nowMs, cancelled)
        }.getOrNull() else null

    fun shortsFillFrom(
        base: com.hhst.youtubelite.shorts.domain.ShortItem,
        detail: com.hhst.youtubelite.shorts.domain.ShortItem,
    ): com.hhst.youtubelite.shorts.domain.ShortItem? {
        if (!load() || base.id != detail.id) return null
        val f = runCatching {
            nativeShortsFillFrom(
                base.id, base.title, base.author, base.channelId, base.artwork,
                base.views, base.likes, base.comments, base.avatar,
                detail.title, detail.author, detail.channelId, detail.artwork,
                detail.views, detail.likes, detail.comments, detail.avatar,
            )
        }.getOrNull()?.takeIf { it.size == 8 } ?: return null
        return base.copy(
            title = f[0], author = f[1], channelId = f[2], artwork = f[3],
            views = f[4], likes = f[5], comments = f[6], avatar = f[7],
        )
    }

    fun castSidxParse(data: ByteArray, dataStartOffset: Long): LongArray? =
        if (load()) runCatching { nativeCastSidxParse(data, dataStartOffset) }.getOrNull()
            ?.takeIf { it.isNotEmpty() } else null

    fun castMediaStatus(
        mediaSessionId: Int, playerState: String?, idleReason: String?,
        hasCurrent: Boolean, currentSeconds: Double,
        hasDuration: Boolean, durationSeconds: Double,
    ): Array<String>? =
        if (load()) runCatching {
            nativeCastMediaStatus(
                mediaSessionId, playerState.orEmpty(), idleReason.orEmpty(),
                hasCurrent, currentSeconds, hasDuration, durationSeconds,
            )
        }.getOrNull()?.takeIf { it.size == 5 } else null

    fun castCodecEncode(message: com.hhst.youtubelite.cast.protocol.CastMessage): ByteArray? =
        if (load()) runCatching {
            nativeCastCodecEncode(
                message.protocolVersion, message.sourceId, message.destinationId,
                message.namespace, message.payloadType, message.payloadUtf8.orEmpty(),
                message.payloadBinary ?: ByteArray(0), message.payloadBinary != null,
            )
        }.getOrNull() else null

    fun castCodecDecode(data: ByteArray): com.hhst.youtubelite.cast.protocol.CastMessage? {
        if (!load()) return null
        val f = runCatching { nativeCastCodecDecode(data) }.getOrNull()
            ?.takeIf { it.size == 8 } ?: return null
        return com.hhst.youtubelite.cast.protocol.CastMessage(
            protocolVersion = f[0].toIntOrNull() ?: return null,
            sourceId = f[1], destinationId = f[2], namespace = f[3],
            payloadType = f[4].toIntOrNull() ?: return null,
            payloadUtf8 = if (f[5] == "1") f[6] else null,
            payloadBinary = if (f[7] == "1") {
                runCatching { nativeCastCodecDecodeBinary(data) }.getOrNull()
            } else null,
        )
    }

    fun watchdogCreate(thresholdMs: Long, stackAfterMs: Long?): Long =
        if (load()) runCatching {
            nativeWatchdogCreate(thresholdMs, stackAfterMs != null, stackAfterMs ?: 0L)
        }.getOrDefault(0L) else 0L

    /** (transitions, stackDue); null when native handle is absent. */
    fun watchdogSample(
        handle: Long, nowMs: Long, value: Long?, eligible: Boolean,
    ): Pair<List<Pair<String, Long>>, Boolean>? {
        if (handle == 0L || !load()) return null
        val rows = runCatching {
            nativeWatchdogSample(handle, nowMs, value != null, value ?: 0L, eligible)
        }.getOrNull()?.takeIf { it.isNotEmpty() } ?: return null
        val transitions = rows.drop(1).mapNotNull { row ->
            val parts = row.split("\t")
            val duration = parts.getOrNull(1)?.toLongOrNull() ?: return@mapNotNull null
            parts[0] to duration
        }
        return transitions to (rows[0] == "1")
    }

    fun watchdogReset(handle: Long, reason: String): List<Pair<String, Long>>? {
        if (handle == 0L || !load()) return null
        val rows = runCatching { nativeWatchdogReset(handle, reason) }.getOrNull() ?: return null
        return rows.mapNotNull { row ->
            val parts = row.split("\t")
            val duration = parts.getOrNull(1)?.toLongOrNull() ?: return@mapNotNull null
            parts[0] to duration
        }
    }

    fun audioTrackKey(formatRow: String): String? =
        if (load()) runCatching { nativeAudioTrackKey(formatRow) }.getOrNull() else null

    fun audioTrackMatches(formatRow: String, trackKey: String): Boolean? =
        if (load()) runCatching { nativeAudioTrackMatches(formatRow, trackKey) }.getOrNull() else null

    fun parseConfig(html: String): String? =
        if (load()) runCatching { nativeParseConfig(html) }.getOrNull() else null

    class MediaWindowResult(val expectedBytes: Long, val total: Long?, val error: String?)

    fun mediaWindowEvaluate(
        queryRange: String?, rangeHeader: String?, contentRange: String?,
        bodyLength: Long, code: Int, kindOrdinal: Int,
        chunkLimit: Long, resourceLength: Long,
    ): MediaWindowResult? {
        if (!load()) return null
        val values = runCatching {
            nativeMediaWindow(
                queryRange.orEmpty(), rangeHeader.orEmpty(), contentRange.orEmpty(),
                bodyLength, code, kindOrdinal, chunkLimit, resourceLength,
            )
        }.getOrNull()?.takeIf { it.size == 4 } ?: return null
        val error = values[3].takeIf { it.isNotEmpty() }
        return MediaWindowResult(
            expectedBytes = values[0].toLongOrNull() ?: return null,
            total = if (values[1] == "1") values[2].toLongOrNull() else null,
            error = error,
        )
    }

    fun dashManifest(pool: Boolean, rows: Array<String>, durationFallback: Long): String? =
        if (load()) runCatching {
            if (pool) nativeDashBuildPool(rows, durationFallback) else nativeDashBuild(rows, durationFallback)
        }.getOrNull()?.takeIf { it.isNotEmpty() } else null

    fun queueOwnerId(signedIn: Boolean, accountId: String?, onBehalfOfUser: String?): String? =
        if (load()) runCatching {
            nativeQueueOwnerId(signedIn, accountId.orEmpty(), onBehalfOfUser.orEmpty())
        }.getOrNull() else null

    internal fun queueRow(item: com.hhst.youtubelite.player.QueueItem): String = listOf(
        escapeRowField(item.videoId), escapeRowField(item.url), escapeRowField(item.title),
        if (item.author != null) "1" else "0", escapeRowField(item.author.orEmpty()),
        if (item.thumbnailUrl != null) "1" else "0", escapeRowField(item.thumbnailUrl.orEmpty()),
    ).joinToString("\t")

    internal fun queueItemFromRow(row: String): com.hhst.youtubelite.player.QueueItem {
        val f = row.split("\t")
        fun get(index: Int) = f.getOrElse(index) { "" }
        return com.hhst.youtubelite.player.QueueItem(
            videoId = unescapeRowField(get(0)),
            url = unescapeRowField(get(1)),
            title = unescapeRowField(get(2)),
            author = if (get(3) == "1") unescapeRowField(get(4)) else null,
            thumbnailUrl = if (get(5) == "1") unescapeRowField(get(6)) else null,
        )
    }

    fun queueSanitize(item: com.hhst.youtubelite.player.QueueItem): com.hhst.youtubelite.player.QueueItem? =
        if (load()) runCatching { nativeQueueSanitize(queueRow(item)) }.getOrNull()
            ?.takeIf { it.isNotEmpty() }?.let(::queueItemFromRow) else null

    fun queueAdd(
        items: List<com.hhst.youtubelite.player.QueueItem>,
        item: com.hhst.youtubelite.player.QueueItem,
        playingId: String?,
    ): List<com.hhst.youtubelite.player.QueueItem>? =
        if (load()) runCatching {
            nativeQueueAdd(items.map(::queueRow).toTypedArray(), queueRow(item), playingId.orEmpty())
        }.getOrNull()?.map(::queueItemFromRow) else null

    fun queueAddNext(
        items: List<com.hhst.youtubelite.player.QueueItem>,
        item: com.hhst.youtubelite.player.QueueItem,
        playingId: String?,
    ): List<com.hhst.youtubelite.player.QueueItem>? =
        if (load()) runCatching {
            nativeQueueAddNext(items.map(::queueRow).toTypedArray(), queueRow(item), playingId.orEmpty())
        }.getOrNull()?.map(::queueItemFromRow) else null

    fun queueRemove(
        items: List<com.hhst.youtubelite.player.QueueItem>, videoId: String,
    ): List<com.hhst.youtubelite.player.QueueItem>? =
        if (load()) runCatching {
            nativeQueueRemove(items.map(::queueRow).toTypedArray(), videoId)
        }.getOrNull()?.map(::queueItemFromRow) else null

    fun queueMove(
        items: List<com.hhst.youtubelite.player.QueueItem>, fromIndex: Int, toIndex: Int,
    ): List<com.hhst.youtubelite.player.QueueItem>? =
        if (load()) runCatching {
            nativeQueueMove(items.map(::queueRow).toTypedArray(), fromIndex, toIndex)
        }.getOrNull()?.map(::queueItemFromRow) else null

    fun queueUpsertPlaying(
        items: List<com.hhst.youtubelite.player.QueueItem>,
        item: com.hhst.youtubelite.player.QueueItem,
    ): List<com.hhst.youtubelite.player.QueueItem>? =
        if (load()) runCatching {
            nativeQueueUpsertPlaying(items.map(::queueRow).toTypedArray(), queueRow(item))
        }.getOrNull()?.map(::queueItemFromRow) else null

    fun queueNextStrict(
        items: List<com.hhst.youtubelite.player.QueueItem>, currentId: String?,
    ): com.hhst.youtubelite.player.QueueItem? =
        if (load()) runCatching {
            nativeQueueNextStrict(items.map(::queueRow).toTypedArray(), currentId.orEmpty())
        }.getOrNull()?.takeIf { it.isNotEmpty() }?.let(::queueItemFromRow) else null

    fun queuePrevious(
        items: List<com.hhst.youtubelite.player.QueueItem>, currentId: String?,
    ): com.hhst.youtubelite.player.QueueItem? =
        if (load()) runCatching {
            nativeQueuePrevious(items.map(::queueRow).toTypedArray(), currentId.orEmpty())
        }.getOrNull()?.takeIf { it.isNotEmpty() }?.let(::queueItemFromRow) else null

    // --- Phase W externals ---

    @JvmStatic external fun nativeDownloadConfigFingerprint(
        videoId: String, quality: String, audioOnly: Boolean, audioTrack: String,
        includeSubtitle: Boolean, subtitleLanguage: String, includeCover: Boolean,
        template: String, attachmentsOnly: Boolean, bitrateHas: Boolean, bitrate: Long,
    ): String

    @JvmStatic external fun nativeSnapshotValidate(
        name: String, sourceName: String, quality: String, audioOnly: Boolean,
        audioTrack: String, includeSubtitle: Boolean, subtitleLanguage: String,
        includeCover: Boolean, template: String, attachmentsOnly: Boolean,
        bitrateHas: Boolean, bitrate: Long, itemRows: Array<String>,
        payloadHas: Boolean, payloadBytes: Long,
    ): LongArray

    @JvmStatic external fun nativeBackoffMs(attempt: Int): Long

    @JvmStatic external fun nativeStableIsDevelopment(version: String): Boolean

    @JvmStatic external fun nativeStableIsNewer(current: String, latest: String): Boolean

    @JvmStatic external fun nativeAnonymousVisitorCookie(headers: String, stored: String): String

    @JvmStatic external fun nativeRecommendationEndpoint(videoId: String): Array<String>

    @JvmStatic external fun nativeResumePositionMs(seconds: Long): Long

    @JvmStatic external fun nativeVoteFor(rating: Int, previous: Int): String

    @JvmStatic external fun nativeRatingExpectedState(rating: Int): String

    @JvmStatic external fun nativeRatingRecognized(state: String): Boolean

    @JvmStatic external fun nativeLiveChatKey(
        hasVideo: Boolean, videoLive: Boolean, chatKey: String, playerLive: Boolean,
        commentsOpen: Boolean, searchOpen: Boolean, fullscreen: Boolean, pip: Boolean,
    ): String

    @JvmStatic external fun nativeSafeCommentUrl(value: String): String

    @JvmStatic external fun nativeCommentTimestamp(value: String): Long

    @JvmStatic external fun nativeAdjustedCommentCount(value: String, delta: Int): String

    @JvmStatic external fun nativeCommentTextRuns(
        body: String, rows: Array<String>, videoId: String,
    ): Array<String>

    @JvmStatic external fun nativeCommentSeekPosition(
        kind: Int, linkId: String, linkUrl: String, secondsHas: Boolean, seconds: Long,
        currentId: String, durationMs: Long, live: Boolean,
    ): Long

    @JvmStatic external fun nativeCommentLinkUrl(
        kind: Int, linkId: String, linkUrl: String, secondsHas: Boolean, seconds: Long,
    ): String

    @JvmStatic external fun nativeGalleryAllowed(url: String): Boolean

    @JvmStatic external fun nativeGalleryEvictionPlan(
        names: Array<String>, mtimes: LongArray, lengths: LongArray, nowMs: Long,
    ): Array<String>

    @JvmStatic external fun nativeGallerySampleSize(width: Int, height: Int): Int

    @JvmStatic external fun nativeThumbnailHostAllowed(url: String): Boolean

    @JvmStatic external fun nativeDeArrowThumbnailUrl(videoId: String, hasTime: Boolean, time: Double): String

    @JvmStatic external fun nativeDeArrowDisplayTitle(hasReplaced: Boolean, replaced: String, original: String): String

    @JvmStatic external fun nativeDeArrowDisplayArtwork(hasReplaced: Boolean, replaced: String, original: String): String

    @JvmStatic external fun nativeShareVideoUrl(videoId: String): String

    @JvmStatic external fun nativeSharePlaylistUrl(playlistId: String): String

    @JvmStatic external fun nativeShareChannelUrl(channelId: String): String

    @JvmStatic external fun nativeWatchPut(
        videoId: String, title: String, channel: String, channelId: String,
        avatarHas: Boolean, avatar: String, artwork: String, views: String, age: String,
        duration: String, live: Boolean, progressHas: Boolean, progress: Float,
    )

    @JvmStatic external fun nativeWatchConsume(videoId: String): Array<String>

    @JvmStatic external fun nativeAutomaticPagingPaused(emptyAutoLoads: Int): Boolean

    @JvmStatic external fun nativeEnumerationCapped(loaded: Int): Boolean

    @JvmStatic external fun nativeSearchMerge(
        title: String, channel: String, channelId: String, views: String, age: String,
        duration: String, artwork: String, avatarHas: Boolean, avatar: String,
        oTitle: String, oChannel: String, oChannelId: String, oViews: String, oAge: String,
        oDuration: String, oArtwork: String, oAvatarHas: Boolean, oAvatar: String,
    ): Array<String>

    @JvmStatic external fun nativeHomeMerge(
        title: String, author: String, metadata: String, artwork: String, duration: String,
        channelId: String, ageHas: Boolean, age: String, avatarHas: Boolean, avatar: String,
        oTitle: String, oAuthor: String, oMetadata: String, oArtwork: String, oDuration: String,
        oChannelId: String, oAgeHas: Boolean, oAge: String, oAvatarHas: Boolean, oAvatar: String,
    ): Array<String>

    @JvmStatic external fun nativeShortsEntryUsable(
        generation: Long, identity: Long, startedMs: Long, nowMs: Long, cancelled: Boolean,
    ): Boolean

    @JvmStatic external fun nativeShortsFillFrom(
        id: String, title: String, author: String, channelId: String, artwork: String,
        views: String, likes: String, comments: String, avatar: String,
        dTitle: String, dAuthor: String, dChannelId: String, dArtwork: String,
        dViews: String, dLikes: String, dComments: String, dAvatar: String,
    ): Array<String>

    @JvmStatic external fun nativeCastSidxParse(data: ByteArray, dataStartOffset: Long): LongArray

    @JvmStatic external fun nativeCastMediaStatus(
        mediaSessionId: Int, playerState: String, idleReason: String,
        hasCurrent: Boolean, currentSeconds: Double,
        hasDuration: Boolean, durationSeconds: Double,
    ): Array<String>

    @JvmStatic external fun nativeCastCodecEncode(
        protocolVersion: Int, sourceId: String, destinationId: String, namespace: String,
        payloadType: Int, payloadUtf8: String, payloadBinary: ByteArray, hasBinary: Boolean,
    ): ByteArray

    @JvmStatic external fun nativeCastCodecDecode(data: ByteArray): Array<String>

    @JvmStatic external fun nativeCastCodecDecodeBinary(data: ByteArray): ByteArray

    @JvmStatic external fun nativeWatchdogCreate(
        thresholdMs: Long, stackAfterHas: Boolean, stackAfterMs: Long,
    ): Long

    @JvmStatic external fun nativeWatchdogSample(
        handle: Long, nowMs: Long, hasValue: Boolean, value: Long, eligible: Boolean,
    ): Array<String>

    @JvmStatic external fun nativeWatchdogReset(handle: Long, reason: String): Array<String>

    @JvmStatic external fun nativeAudioTrackKey(row: String): String

    @JvmStatic external fun nativeAudioTrackMatches(row: String, trackKey: String): Boolean

    @JvmStatic external fun nativeParseConfig(html: String): String

    @JvmStatic external fun nativeMediaWindow(
        queryRange: String, rangeHeader: String, contentRange: String,
        bodyLength: Long, code: Int, kindOrdinal: Int,
        chunkLimit: Long, resourceLength: Long,
    ): Array<String>

    @JvmStatic external fun nativeDashBuild(rows: Array<String>, durationFallback: Long): String

    @JvmStatic external fun nativeDashBuildPool(rows: Array<String>, durationFallback: Long): String

    @JvmStatic external fun nativeQueueOwnerId(
        signedIn: Boolean, accountId: String, onBehalfOfUser: String,
    ): String

    @JvmStatic external fun nativeQueueSanitize(row: String): String

    @JvmStatic external fun nativeQueueAdd(
        rows: Array<String>, itemRow: String, playingId: String,
    ): Array<String>

    @JvmStatic external fun nativeQueueAddNext(
        rows: Array<String>, itemRow: String, playingId: String,
    ): Array<String>

    @JvmStatic external fun nativeQueueRemove(rows: Array<String>, videoId: String): Array<String>

    @JvmStatic external fun nativeQueueMove(
        rows: Array<String>, fromIndex: Int, toIndex: Int,
    ): Array<String>

    @JvmStatic external fun nativeQueueUpsertPlaying(
        rows: Array<String>, itemRow: String,
    ): Array<String>

    @JvmStatic external fun nativeQueueNextStrict(
        rows: Array<String>, currentId: String,
    ): String

    @JvmStatic external fun nativeQueuePrevious(
        rows: Array<String>, currentId: String,
    ): String
}
