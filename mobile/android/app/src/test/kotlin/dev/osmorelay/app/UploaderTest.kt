package dev.osmorelay.app

import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * The client against a fake that implements mobile/PROTOCOL.md — the same
 * role FakeRelay plays in the Swift suite.
 */
class UploaderTest {
    private lateinit var server: MockWebServer
    private lateinit var fake: FakeRelay
    private lateinit var uploader: Uploader

    @Before fun setUp() {
        fake = FakeRelay()
        server = MockWebServer()
        server.dispatcher = fake
        server.start()
        uploader = Uploader(ServerConfig(server.url("/").toString().trimEnd('/'), "test-token"))
    }

    @After fun tearDown() {
        server.shutdown()
    }

    @Test fun fullUploadRoundTrip() {
        val payload = ByteArray(10_000) { (it % 256).toByte() }
        val record = uploader.upload("clip.mp4", payload.size.toLong(), "clip.mp4:10000:1",
            bytesAt = { range -> payload.sliceArray(range.first.toInt()..range.last.toInt()) })
        assertEquals(payload.size, record.bytes)
        assertEquals("video", record.kind)
        assertEquals(payload.toList(), fake.assembled("clip.mp4:10000:1").toList())
    }

    @Test fun resumeDoesNotResendBankedBytes() {
        val payload = ByteArray(8_000) { (it % 256).toByte() }
        val fp = "clip.mp4:8000:7"
        val opened = uploader.open("clip.mp4", 8000, fp)
        uploader.putChunk(opened.id, 0, payload.sliceArray(0 until 2048))

        fake.sentOffsets.clear()
        val record = uploader.upload("clip.mp4", 8000, fp,
            bytesAt = { range -> payload.sliceArray(range.first.toInt()..range.last.toInt()) })
        assertEquals(8000, record.bytes)
        assertFalse("re-sent banked bytes", fake.sentOffsets.contains(0))
        assertTrue(fake.sentOffsets.isNotEmpty())
    }

    @Test fun prematureFinalizeSurfacesAsIncomplete() {
        val opened = uploader.open("a.mp4", 100, "fp-x")
        try {
            uploader.finalize(opened.id)
            throw AssertionError("expected Incomplete")
        } catch (e: UploadError.Incomplete) {
            assertEquals(listOf(listOf(0, 99)), e.missing)
        }
    }

    @Test fun chunkRetryRidesOutTransientFailures() {
        fake.failNextChunks = 2
        val payload = ByteArray(3000) { 0xAB.toByte() }
        val record = uploader.upload("retry.mp4", 3000, "retry-1",
            bytesAt = { range -> payload.sliceArray(range.first.toInt()..range.last.toInt()) })
        assertEquals(3000, record.bytes)
    }

    @Test fun wrongTokenIsRejected() {
        val bad = Uploader(ServerConfig(server.url("/").toString().trimEnd('/'), "wrong"))
        try {
            bad.open("a.mp4", 1, "f")
            throw AssertionError("expected 401")
        } catch (e: UploadError.Http) {
            assertEquals(401, e.status)
        }
    }

    // MARK: - fake server

    class FakeRelay : Dispatcher() {
        data class Upload(
            val name: String, val size: Int, val fingerprint: String,
            var received: List<List<Int>> = emptyList(),
            val bytes: MutableMap<Int, Byte> = mutableMapOf(),
        )

        val uploads = mutableMapOf<String, Upload>()
        val completedBytes = mutableMapOf<String, ByteArray>()
        val sentOffsets = mutableListOf<Int>()
        var failNextChunks = 0
        private var nextId = 1L

        fun assembled(fingerprint: String): ByteArray {
            completedBytes[fingerprint]?.let { return it }
            val upload = uploads.values.first { it.fingerprint == fingerprint }
            return ByteArray(upload.size) { i -> upload.bytes[i] ?: 0 }
        }

        override fun dispatch(request: RecordedRequest): MockResponse {
            if (request.getHeader("Authorization") != "Bearer test-token") {
                return json(401, JSONObject().put("error", "missing or invalid token"))
            }
            val path = request.path!!.substringBefore("?")
            if (path == "/api/upload/init") {
                val body = JSONObject(request.body.readUtf8())
                val name = body.getString("name")
                val size = body.getInt("size")
                val fingerprint = body.getString("fingerprint")
                val existing = uploads.entries.firstOrNull {
                    it.value.fingerprint == fingerprint && fingerprint.isNotEmpty()
                        && it.value.name == name && it.value.size == size
                }
                if (existing != null) {
                    return json(200, JSONObject()
                        .put("id", existing.key).put("chunk_size", 2048)
                        .put("missing", JSONArray(RangeMath.missing(existing.value.received, size)))
                        .put("resumed", true))
                }
                val id = "id${nextId++}"
                uploads[id] = Upload(name, size, fingerprint)
                return json(200, JSONObject()
                    .put("id", id).put("chunk_size", 2048)
                    .put("missing", JSONArray(listOf(listOf(0, size - 1))))
                    .put("resumed", false))
            }
            val parts = path.trim('/').split("/")
            if (parts.size < 3 || parts[1] != "upload") return json(404, JSONObject())
            val id = parts[2]
            val upload = uploads[id] ?: return json(404, JSONObject().put("error", "unknown upload id"))
            val missing = RangeMath.missing(upload.received, upload.size)
            return when {
                parts.size == 3 ->
                    json(200, JSONObject()
                        .put("id", id).put("name", upload.name).put("size", upload.size)
                        .put("received_bytes", RangeMath.covered(upload.received))
                        .put("missing", JSONArray(missing)).put("age_seconds", 1.0))
                parts[3] == "chunk" -> {
                    if (failNextChunks > 0) {
                        failNextChunks--
                        return json(500, JSONObject().put("error", "boom"))
                    }
                    val offset = request.path!!.substringAfter("offset=").substringBefore("&").toInt()
                    val body = request.body.readByteArray()
                    if (body.isEmpty() || offset < 0 || offset + body.size > upload.size) {
                        return json(416, JSONObject().put("error", "bad chunk"))
                    }
                    sentOffsets.add(offset)
                    body.forEachIndexed { i, byte -> upload.bytes[offset + i] = byte }
                    upload.received = RangeMath.merge(upload.received + listOf(listOf(offset, offset + body.size - 1)))
                    json(200, JSONObject()
                        .put("id", id).put("received_bytes", RangeMath.covered(upload.received))
                        .put("size", upload.size)
                        .put("missing", JSONArray(RangeMath.missing(upload.received, upload.size))))
                }
                parts[3] == "finalize" ->
                    if (missing.isNotEmpty()) {
                        json(409, JSONObject()
                            .put("error", "upload is incomplete")
                            .put("missing", JSONArray(missing)))
                    } else {
                        val bytes = ByteArray(upload.size) { i -> upload.bytes[i] ?: 0 }
                        completedBytes[upload.fingerprint] = bytes
                        uploads.remove(id)
                        json(201, JSONObject()
                            .put("id", "abc123").put("name", upload.name).put("original", upload.name)
                            .put("bytes", upload.size).put("kind", "video").put("mime", "video/mp4")
                            .put("received_at", "2026-10-12T00:00:00+00:00").put("elapsed", 1.0)
                            .put("path", "/inbox/${upload.name}").put("imported_to", JSONObject.NULL))
                    }
                else -> json(404, JSONObject())
            }
        }

        private fun json(status: Int, body: JSONObject): MockResponse =
            MockResponse().setResponseCode(status).setBody(body.toString())
    }
}
