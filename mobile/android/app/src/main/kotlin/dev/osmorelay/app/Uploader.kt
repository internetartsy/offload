package dev.osmorelay.app

import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject
import java.io.IOException

data class ServerConfig(val baseUrl: String, val token: String)

data class InitResponse(val id: String, val chunkSize: Int, val missing: List<List<Int>>, val resumed: Boolean)
data class ChunkResponse(val id: String, val receivedBytes: Int, val size: Int, val missing: List<List<Int>>)
data class UploadState(val id: String, val name: String, val size: Int, val receivedBytes: Int, val missing: List<List<Int>>)
data class FileRecord(val id: String, val name: String, val bytes: Int, val kind: String, val importedTo: String?)

sealed class UploadError(message: String) : IOException(message) {
    class Http(val status: Int, serverMessage: String) : UploadError("HTTP $status: $serverMessage")
    class Incomplete(val missing: List<List<Int>>) : UploadError("upload incomplete, still missing $missing")
    object BadResponse : UploadError("server returned something unparseable")
}

/**
 * Client for the OsmoRelay chunked upload protocol (mobile/PROTOCOL.md).
 *
 * Blocking calls — always invoke off the main thread. [bytesAt] supplies file
 * bytes for a range so callers stream from disk and tests feed synthetic data.
 */
class Uploader(
    private val config: ServerConfig,
    private val client: OkHttpClient = OkHttpClient(),
    private val chunkAttempts: Int = 4,
    private val maxRounds: Int = 4,
) {
    companion object {
        fun fingerprint(name: String, size: Long, lastModified: Long) = "$name:$size:$lastModified"
    }

    fun upload(
        name: String,
        size: Long,
        fingerprint: String,
        bytesAt: (LongRange) -> ByteArray,
        onProgress: ((Double) -> Unit)? = null,
    ): FileRecord {
        val opened = open(name, size, fingerprint)
        var gaps = opened.missing
        onProgress?.invoke(fractionDone(gaps, size))

        var rounds = 0
        while (gaps.isNotEmpty() && rounds < maxRounds) {
            for (gap in gaps) {
                try {
                    sendGap(opened.id, gap, opened.chunkSize, size, bytesAt, onProgress)
                } catch (e: IOException) {
                    break // re-sync from the server, retry the round
                }
            }
            gaps = state(opened.id).missing
            onProgress?.invoke(fractionDone(gaps, size))
            rounds++
        }
        if (gaps.isNotEmpty()) throw UploadError.Incomplete(gaps)
        return finalize(opened.id)
    }

    private fun sendGap(
        id: String, gap: List<Int>, chunkSize: Int, size: Long,
        bytesAt: (LongRange) -> ByteArray, onProgress: ((Double) -> Unit)?,
    ) {
        var offset = gap[0].toLong()
        val end = gap[1].toLong()
        while (offset <= end) {
            val stop = minOf(offset + chunkSize, end + 1)
            val data = bytesAt(offset until stop)
            val response = putChunk(id, offset, data)
            onProgress?.invoke(fractionDone(response.missing, size))
            offset = stop
        }
    }

    private fun fractionDone(gaps: List<List<Int>>, size: Long): Double {
        if (size <= 0) return 1.0
        val remaining = gaps.sumOf { (it[1] - it[0] + 1).toLong() }
        return 1.0 - remaining.toDouble() / size.toDouble()
    }

    fun open(name: String, size: Long, fingerprint: String): InitResponse {
        val body = JSONObject()
            .put("name", name).put("size", size).put("fingerprint", fingerprint)
            .toString().toRequestBody("application/json".toMediaType())
        val json = post("/api/upload/init", body)
        return InitResponse(
            id = json.getString("id"),
            chunkSize = json.getInt("chunk_size"),
            missing = json.getJSONArray("missing").toIntPairs(),
            resumed = json.getBoolean("resumed"),
        )
    }

    fun state(id: String): UploadState {
        val json = get("/api/upload/$id")
        return UploadState(
            id = json.getString("id"),
            name = json.getString("name"),
            size = json.getInt("size"),
            receivedBytes = json.getInt("received_bytes"),
            missing = json.getJSONArray("missing").toIntPairs(),
        )
    }

    fun putChunk(id: String, offset: Long, data: ByteArray): ChunkResponse {
        var last: IOException = UploadError.BadResponse
        for (attempt in 0..chunkAttempts) {
            try {
                val body = data.toRequestBody("application/octet-stream".toMediaType())
                val json = post("/api/upload/$id/chunk?offset=$offset", body)
                return ChunkResponse(
                    id = json.getString("id"),
                    receivedBytes = json.getInt("received_bytes"),
                    size = json.getInt("size"),
                    missing = json.getJSONArray("missing").toIntPairs(),
                )
            } catch (e: IOException) {
                last = e
                if (attempt < chunkAttempts) Thread.sleep(400L shl attempt)
            }
        }
        throw last
    }

    fun finalize(id: String): FileRecord {
        val json = post("/api/upload/$id/finalize", "{}".toRequestBody("application/json".toMediaType()))
        return FileRecord(
            id = json.getString("id"),
            name = json.getString("name"),
            bytes = json.getInt("bytes"),
            kind = json.getString("kind"),
            importedTo = if (json.isNull("imported_to")) null else json.getString("imported_to"),
        )
    }

    private fun authed(path: String): Request.Builder =
        Request.Builder()
            .url(config.baseUrl.trimEnd('/') + path)
            .header("Authorization", "Bearer ${config.token}")

    private fun get(path: String): JSONObject =
        authed(path).get().execute()

    private fun post(path: String, body: okhttp3.RequestBody): JSONObject =
        authed(path).post(body).execute()

    private fun Request.Builder.execute(): JSONObject {
        client.newCall(build()).execute().use { response ->
            val text = response.body?.string().orEmpty()
            if (!response.isSuccessful) {
                val message = tryParseError(text)
                if (response.code == 409) {
                    val missing = tryParseMissing(text)
                    if (missing != null) throw UploadError.Incomplete(missing)
                }
                throw UploadError.Http(response.code, message)
            }
            try {
                return JSONObject(text)
            } catch (e: Exception) {
                throw UploadError.BadResponse
            }
        }
    }

    private fun tryParseError(text: String): String =
        try { JSONObject(text).optString("error", "request failed") }
        catch (e: Exception) { "request failed" }

    private fun tryParseMissing(text: String): List<List<Int>>? =
        try { JSONObject(text).getJSONArray("missing").toIntPairs() }
        catch (e: Exception) { null }

    private fun org.json.JSONArray.toIntPairs(): List<List<Int>> =
        (0 until length()).map { i ->
            val pair = getJSONArray(i)
            listOf(pair.getInt(0), pair.getInt(1))
        }
}
