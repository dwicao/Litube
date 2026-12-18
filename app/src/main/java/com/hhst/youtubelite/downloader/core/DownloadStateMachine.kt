package com.hhst.youtubelite.downloader.core

import com.hhst.youtubelite.NativeBridge

enum class BackgroundDecision {
    APPLY,
    STALE_GENERATION,
    USER_PAUSE,
    USER_CANCEL,
    COMPLETED_HOLDS,
    FAILED_HOLDS,
}

/**
 * Phase/status/generation rules. Encoded here so tests can pin the matrix.
 * The rules live in Rust (`litube-downloader::state_machine`) and are reached
 * through enum ordinals in one JNI call per query; the Kotlin bodies below
 * are the identical host fallback.
 */
object DownloadStateMachine {

    private val activeStatuses = setOf(
        DownloadStatus.QUEUED,
        DownloadStatus.RUNNING,
        DownloadStatus.WAITING_NETWORK,
        DownloadStatus.WAITING_SYSTEM,
        DownloadStatus.PAUSING,
    )

    fun acceptBackground(
        task: DownloadTask,
        generation: Long,
        incoming: DownloadStatus,
    ): BackgroundDecision {
        NativeBridge.acceptBackground(
            generation, task.executionGeneration, task.userCancelled, task.userPaused,
            task.status.ordinal, task.phase.ordinal, task.completion.ordinal, incoming.ordinal,
        )?.let { ordinal ->
            return BackgroundDecision.entries.getOrNull(ordinal) ?: BackgroundDecision.APPLY
        }
        if (generation != task.executionGeneration) return BackgroundDecision.STALE_GENERATION
        if (task.userCancelled || task.status == DownloadStatus.CANCELLED) {
            return BackgroundDecision.USER_CANCEL
        }
        val paused = task.userPaused ||
            task.status == DownloadStatus.PAUSED ||
            task.status == DownloadStatus.PAUSING
        if (paused && incoming in activeStatuses) return BackgroundDecision.USER_PAUSE
        if (task.status == DownloadStatus.FAILED && incoming in activeStatuses) {
            return BackgroundDecision.FAILED_HOLDS
        }
        if (task.phase == DownloadPhase.COMPLETE &&
            task.completion == CompletionKind.FULL &&
            incoming in activeStatuses
        ) {
            return BackgroundDecision.COMPLETED_HOLDS
        }
        return BackgroundDecision.APPLY
    }

    fun completionOf(assets: List<DownloadAsset>): CompletionKind {
        val published = BooleanArray(assets.size) { assets[it].published }
        NativeBridge.completionOf(published)?.let { ordinal ->
            return CompletionKind.entries.getOrNull(ordinal) ?: CompletionKind.NONE
        }
        if (assets.isEmpty()) return CompletionKind.NONE
        val publishedCount = assets.count { it.published }
        return when {
            publishedCount == assets.size -> CompletionKind.FULL
            publishedCount > 0 -> CompletionKind.PARTIAL
            else -> CompletionKind.NONE
        }
    }

    fun fullyDownloaded(assets: List<DownloadAsset>): Boolean {
        val published = BooleanArray(assets.size) { assets[it].published }
        NativeBridge.fullyDownloaded(published)?.let { return it }
        return assets.isNotEmpty() && assets.all { it.published }
    }

    fun fileAvailability(assets: List<DownloadAsset>): FileAvailability {
        val published = BooleanArray(assets.size) { assets[it].published }
        val ordinals = IntArray(assets.size) { assets[it].fileAvailability.ordinal }
        NativeBridge.fileAvailability(published, ordinals)?.let { ordinal ->
            return FileAvailability.entries.getOrNull(ordinal) ?: FileAvailability.MISSING
        }
        val publishedAssets = assets.filter { it.published }
        if (publishedAssets.isEmpty()) return FileAvailability.MISSING
        if (publishedAssets.any { it.fileAvailability == FileAvailability.INACCESSIBLE }) {
            return FileAvailability.INACCESSIBLE
        }
        if (publishedAssets.any { it.fileAvailability == FileAvailability.MISSING }) {
            return FileAvailability.MISSING
        }
        return FileAvailability.EXISTS
    }

    fun rollupPhase(assets: List<DownloadAsset>, current: DownloadPhase): DownloadPhase {
        val published = BooleanArray(assets.size) { assets[it].published }
        val failed = BooleanArray(assets.size) { assets[it].failed }
        NativeBridge.rollupPhase(published, failed, current.ordinal)?.let { ordinal ->
            return DownloadPhase.entries.getOrNull(ordinal) ?: current
        }
        return if (assets.isNotEmpty() && assets.all { it.published || it.failed }) {
            DownloadPhase.COMPLETE
        } else {
            current
        }
    }

    fun rollupStatus(assets: List<DownloadAsset>, task: DownloadTask): DownloadStatus {
        val published = BooleanArray(assets.size) { assets[it].published }
        val failed = BooleanArray(assets.size) { assets[it].failed }
        NativeBridge.rollupStatus(
            published, failed, task.userCancelled, task.userPaused, task.status.ordinal,
        )?.let { ordinal ->
            return DownloadStatus.entries.getOrNull(ordinal) ?: task.status
        }
        if (task.userCancelled) return DownloadStatus.CANCELLED
        if (task.userPaused) return DownloadStatus.PAUSED
        val allTerminal = assets.all { it.published || it.failed }
        val anyFailed = assets.any { it.failed }
        return when {
            allTerminal && anyFailed -> DownloadStatus.FAILED
            allTerminal && assets.all { it.published } -> DownloadStatus.QUEUED
            else -> task.status
        }
    }
}
