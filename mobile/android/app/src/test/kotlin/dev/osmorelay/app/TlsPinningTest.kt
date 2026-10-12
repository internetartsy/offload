package dev.osmorelay.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.MessageDigest

class TlsPinningTest {
    @Test fun fingerprintMatchesManualSha256() {
        val der = ByteArray(256) { it.toByte() }
        val expected = MessageDigest.getInstance("SHA-256").digest(der)
            .joinToString(":") { "%02X".format(it) }
        assertEquals(expected, TlsPinning.fingerprintOf(der))
    }

    @Test fun fingerprintIsColonSeparatedUppercaseHex() {
        val fp = TlsPinning.fingerprintOf(ByteArray(32) { 0xAB.toByte() })
        assertTrue(fp, fp.matches(Regex("([0-9A-F]{2}:){31}[0-9A-F]{2}")))
    }

    @Test fun normalizeAcceptsBareLowercaseHex() {
        val bare = "ab".repeat(32)
        val expected = "AB:".repeat(31) + "AB"
        assertEquals(expected, TlsPinning.normalize(bare))
    }

    @Test fun normalizeStripsWhitespace() {
        val spaced = TlsPinning.fingerprintOf(ByteArray(32) { 1 }).replace(":", "  ")
        assertEquals(95, TlsPinning.normalize(spaced).length)
    }

    @Test(expected = IllegalArgumentException::class)
    fun shortFingerprintIsRejected() {
        TlsPinning.trustManagerFor("ABCD")
    }

    @Test fun nullPinFallsBackToSystemTrust() {
        // Must not throw: system trust always exists.
        TlsPinning.trustManagerFor(null)
    }
}
