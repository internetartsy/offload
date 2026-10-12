package dev.osmorelay.app

import java.net.Socket
import java.security.MessageDigest
import java.security.cert.Certificate
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocketFactory
import javax.net.ssl.X509TrustManager

/**
 * Trust-on-first-use certificate pinning, mirroring the browser flow.
 *
 * The user reads the fingerprint off the desktop console and pastes it into
 * the app once per server certificate (which is stable across restarts).
 * Exact match required — no "accept anything once" fallback, which would
 * train users to click through real attacks.
 */
object TlsPinning {
    /** SHA-256 fingerprint of DER bytes, AA:BB:CC style. */
    fun fingerprintOf(der: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(der)
            .joinToString(":") { "%02X".format(it) }

    fun fingerprintOf(cert: Certificate): String =
        fingerprintOf(cert.encoded)

    /** Accepts pasted fingerprints with or without colons, any case. */
    fun normalize(input: String): String =
        input.uppercase().filter { it.isDigit() || it in 'A'..'F' }
            .chunked(2).joinToString(":")

    /**
     * Trust manager that accepts the system CAs *plus* exactly the pinned
     * fingerprint. Pass null to use system trust only (fails closed on
     * self-signed certificates, with a clear error).
     */
    fun trustManagerFor(pinned: String?): X509TrustManager {
        if (pinned.isNullOrBlank()) return systemTrustManager()
        val want = normalize(pinned)
        require(want.length == 95) { "fingerprint must be 32 hex bytes (got ${want.length / 3})" }
        val system = systemTrustManager()
        return object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) =
                system.checkClientTrusted(chain, authType)

            override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
                if (chain.isNotEmpty() && fingerprintOf(chain[0]) == want) return
                try {
                    system.checkServerTrusted(chain, authType)
                } catch (e: CertificateException) {
                    throw CertificateException(
                        "server certificate does not match the pinned fingerprint", e)
                }
            }

            override fun getAcceptedIssuers(): Array<X509Certificate> = system.acceptedIssuers
        }
    }

    fun socketFactoryFor(pinned: String?): SSLSocketFactory {
        val context = SSLContext.getInstance("TLS")
        context.init(null, arrayOf(trustManagerFor(pinned)), null)
        return context.socketFactory
    }

    private fun systemTrustManager(): X509TrustManager {
        val factory = javax.net.ssl.TrustManagerFactory.getInstance(
            javax.net.ssl.TrustManagerFactory.getDefaultAlgorithm())
        factory.init(null as java.security.KeyStore?)
        return factory.trustManagers.filterIsInstance<X509TrustManager>().first()
    }
}
