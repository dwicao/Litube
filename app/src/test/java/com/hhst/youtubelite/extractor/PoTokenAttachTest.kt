package com.hhst.youtubelite.extractor

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PoTokenAttachTest {

    @Test fun appendsPotToExistingQuery() {
        assertEquals(
            "https://r1.googlevideo.com/videoplayback?expire=99&pot=tok123",
            MscPlayback.appendPoToken("https://r1.googlevideo.com/videoplayback?expire=99", "tok123"),
        )
    }

    @Test fun appendsPotWithoutQuery() {
        assertEquals(
            "https://r1.googlevideo.com/videoplayback?pot=tok123",
            MscPlayback.appendPoToken("https://r1.googlevideo.com/videoplayback", "tok123"),
        )
    }

    @Test fun encodesReservedTokenBytes() {
        assertEquals(
            "https://x/v?pot=a%2Bb%2Fc%3Dd%20e",
            MscPlayback.appendPoToken("https://x/v", "a+b/c=d e"),
        )
        assertEquals(
            "https://x/v?pot=abc-DEF_123.~",
            MscPlayback.appendPoToken("https://x/v", "abc-DEF_123.~"),
        )
    }

    @Test fun detectsExistingPotAndExpiry() {
        val url = "https://r1.googlevideo.com/videoplayback?expire=1893456000&pot=xyz&itag=299"
        assertEquals("xyz", MscPlayback.urlParameter("pot", url))
        assertEquals("1893456000", MscPlayback.urlParameter("expire", url))
        assertNull(MscPlayback.urlParameter("pot", "https://x/v?itag=299"))
        assertNull(MscPlayback.urlParameter("pot", "https://x/v"))
    }
}
