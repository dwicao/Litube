package com.hhst.youtubelite.ui.about

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import java.security.MessageDigest

/**
 * The `update.json` asset published next to every GitHub release APK by CI
 * (see `.github/workflows/android.yml`). It is the in-app updater's only
 * source of truth: version to compare, where to download, and the SHA-256
 * + size the downloaded bytes must match before installation is offered.
 */
data class UpdateManifest(
    val version: String,
    val apkUrl: String,
    val sha256: String,
    val size: Long,
) {
    /** True only for a byte-identical download of the published asset. */
    fun matches(bytes: ByteArray): Boolean =
        bytes.size.toLong() == size &&
            sha256Hex(bytes).equals(sha256, ignoreCase = true)

    companion object {
        /** Stable URL of the newest stable release's manifest. */
        const val LATEST_URL =
            "https://github.com/dwicao/Litube-rust/releases/latest/download/update.json"

        private const val TRUSTED_APK_PREFIX =
            "https://github.com/dwicao/Litube-rust/releases/download/"

        /** Null on any malformed, incomplete, or untrusted payload. */
        fun parse(body: String): UpdateManifest? {
            val json = runCatching { Json.parseToJsonElement(body).jsonObject }
                .getOrNull() ?: return null
            fun text(key: String): String? = (json[key] as? JsonPrimitive)
                ?.takeUnless { it is JsonNull }
                ?.content
                ?.takeIf { it.isNotBlank() }
            val version = text("version") ?: return null
            val apkUrl = text("apkUrl") ?: return null
            val sha256 = text("sha256") ?: return null
            val size = (json["size"] as? JsonPrimitive)
                ?.takeUnless { it is JsonNull }
                ?.content
                ?.toLongOrNull()
                ?: return null
            if (size <= 0) return null
            if (!sha256.matches(Regex("[0-9a-fA-F]{64}"))) return null
            if (!isTrustedApkUrl(apkUrl)) return null
            return UpdateManifest(version, apkUrl, sha256.lowercase(), size)
        }

        /**
         * Only APK assets served from this repo's own release downloads are
         * installable; anything else (other host, plain HTTP, path tricks)
         * rejects the whole manifest.
         */
        fun isTrustedApkUrl(url: String): Boolean =
            url.startsWith(TRUSTED_APK_PREFIX) &&
                url.endsWith(".apk") &&
                !url.contains("..")

        fun sha256Hex(bytes: ByteArray): String =
            MessageDigest.getInstance("SHA-256").digest(bytes)
                .joinToString("") { "%02x".format(it.toInt() and 0xFF) }
    }
}
