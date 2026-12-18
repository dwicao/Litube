package com.hhst.youtubelite.ui.about

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateManifestTest {

    private val sha256OfAbc =
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"

    private fun manifestJson(
        version: String = "5.2.0",
        apkUrl: String =
            "https://github.com/dwicao/Litube-rust/releases/download/v5.2.0/Litube-5.2.0.apk",
        sha256: String =
            "50eb02f21650857788a471fb78c00663dd561284fed824e61cc6da34e5a551dd",
        size: String = "10393887",
    ): String =
        """{"version":"$version","apkUrl":"$apkUrl","sha256":"$sha256","size":$size}"""

    @Test
    fun parseValidManifest() {
        val parsed = UpdateManifest.parse(manifestJson())
        assertNotNull(parsed)
        assertEquals("5.2.0", parsed!!.version)
        assertEquals(
            "https://github.com/dwicao/Litube-rust/releases/download/v5.2.0/Litube-5.2.0.apk",
            parsed.apkUrl,
        )
        assertEquals(
            "50eb02f21650857788a471fb78c00663dd561284fed824e61cc6da34e5a551dd",
            parsed.sha256,
        )
        assertEquals(10_393_887L, parsed.size)
    }

    @Test
    fun parseRejectsMalformedPayloads() {
        assertNull(UpdateManifest.parse("not json"))
        assertNull(UpdateManifest.parse("{}"))
        assertNull(UpdateManifest.parse(manifestJson(version = "")))
        assertNull(UpdateManifest.parse(manifestJson(size = "0")))
        assertNull(UpdateManifest.parse(manifestJson(size = "-1")))
        assertNull(UpdateManifest.parse(manifestJson(size = "\"big\"")))
        assertNull(UpdateManifest.parse(manifestJson(sha256 = "abc")))
        assertNull(UpdateManifest.parse(manifestJson(sha256 = "g".repeat(64))))
    }

    @Test
    fun parseRejectsUntrustedApkUrls() {
        assertNull(
            UpdateManifest.parse(
                manifestJson(apkUrl = "https://evil.example.com/Litube-5.2.0.apk"),
            ),
        )
        assertNull(
            UpdateManifest.parse(
                manifestJson(
                    apkUrl =
                        "http://github.com/dwicao/Litube-rust/releases/download/v5.2.0/Litube-5.2.0.apk",
                ),
            ),
        )
        assertNull(
            UpdateManifest.parse(
                manifestJson(
                    apkUrl =
                        "https://github.com/dwicao/Litube-rust/releases/download.evil.com/Litube-5.2.0.apk",
                ),
            ),
        )
        assertNull(
            UpdateManifest.parse(
                manifestJson(
                    apkUrl =
                        "https://github.com/dwicao/Litube-rust/releases/download/../Litube-5.2.0.apk",
                ),
            ),
        )
        assertTrue(
            UpdateManifest.isTrustedApkUrl(
                "https://github.com/dwicao/Litube-rust/releases/download/v5.2.0/Litube-5.2.0.apk",
            ),
        )
        assertFalse(UpdateManifest.isTrustedApkUrl("https://example.com/x.apk"))
    }

    @Test
    fun sha256HexKnownVectors() {
        assertEquals(
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            UpdateManifest.sha256Hex(ByteArray(0)),
        )
        assertEquals(sha256OfAbc, UpdateManifest.sha256Hex("abc".toByteArray()))
    }

    @Test
    fun matchesRequiresExactBytes() {
        val manifest = UpdateManifest(
            version = "1.0.0",
            apkUrl =
                "https://github.com/dwicao/Litube-rust/releases/download/v1.0.0/Litube-1.0.0.apk",
            sha256 = sha256OfAbc.uppercase(),
            size = 3,
        )
        assertTrue(manifest.matches("abc".toByteArray()))
        assertFalse(manifest.matches("abcd".toByteArray()))
        assertFalse(manifest.matches("abd".toByteArray()))
        assertFalse(manifest.matches(ByteArray(0)))
    }
}
