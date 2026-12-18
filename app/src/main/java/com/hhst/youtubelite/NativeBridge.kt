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

    @JvmStatic external fun nativeVersion(): String

    @JvmStatic external fun nativeVideoId(input: String): String

    @JvmStatic external fun nativeStartPositionMs(input: String): Long

    /** Rust `ContentLink` kind ("video", "playlist", ...) or null when unparseable. */
    fun contentLinkKind(url: String?): String? {
        if (url.isNullOrBlank() || !load()) return null
        return runCatching { nativeContentLinkKind(url) }.getOrNull()?.takeIf { it.isNotBlank() }
    }

    @JvmStatic external fun nativeContentLinkKind(input: String): String
}
