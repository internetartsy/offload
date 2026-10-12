package dev.osmorelay.app

import android.net.Uri
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.documentfile.provider.DocumentFile
import kotlin.concurrent.thread

class MainActivity : AppCompatActivity() {
    private lateinit var urlField: EditText
    private lateinit var tokenField: EditText
    private lateinit var fingerprintField: EditText
    private lateinit var statusView: TextView
    private lateinit var progressBar: ProgressBar
    private lateinit var logView: TextView

    private val pickFile = registerForActivityResult(ActivityResultContracts.GetContent()) { uri: Uri? ->
        if (uri != null) send(uri)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        urlField = EditText(this).apply { hint = "Server URL  (https://192.168.1.5:8787)" }
        tokenField = EditText(this).apply { hint = "Token (from the QR code or terminal)" }
        fingerprintField = EditText(this).apply {
            hint = "Certificate fingerprint (paste once, from the desktop)"
        }
        val pickButton = Button(this).apply {
            text = "Choose file and send"
            setOnClickListener { pickFile.launch("*/*") }
        }
        statusView = TextView(this)
        progressBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 100 }
        logView = TextView(this).apply { text = "Idle." }

        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 48, 48, 48)
            addView(urlField)
            addView(tokenField)
            addView(fingerprintField)
            addView(pickButton)
            addView(statusView)
            addView(progressBar)
            addView(logView)
        }
        setContentView(layout)
    }

    private fun send(uri: Uri) {
        val doc = DocumentFile.fromSingleUri(this, uri) ?: return runOnUiThread {
            statusView.text = "Cannot read that file."
        }
        val name = doc.name ?: "upload.bin"
        val size = doc.length()
        val modified = doc.lastModified()
        val config = ServerConfig(urlField.text.toString().trim(), tokenField.text.toString().trim())

        val pinned = fingerprintField.text.toString().trim().ifBlank { null }
        val client = try {
            okhttp3.OkHttpClient.Builder()
                .sslSocketFactory(
                    TlsPinning.socketFactoryFor(pinned),
                    TlsPinning.trustManagerFor(pinned))
                .build()
        } catch (e: IllegalArgumentException) {
            statusView.text = "Bad fingerprint: ${e.message}"
            return
        }
        val uploader = Uploader(config, client)
        val fingerprint = Uploader.fingerprint(name, size, modified)

        statusView.text = "Sending $name…"
        thread {
            // Content URIs are forward-only streams, but resume needs random
            // access to re-read banked ranges. Stage to a temp file first;
            // correctness over cleverness for multi-gigabyte clips.
            val tmp = createTempFile("osmo", ".bin", cacheDir)
            try {
                contentResolver.openInputStream(uri)!!.use { input ->
                    tmp.outputStream().use { output -> input.copyTo(output) }
                }
                java.io.RandomAccessFile(tmp, "r").use { raf ->
                    val record = uploader.upload(name, size, fingerprint, bytesAt = { range ->
                        val want = (range.last - range.first + 1).toInt()
                        ByteArray(want).also {
                            raf.seek(range.first)
                            raf.readFully(it)
                        }
                    }, onProgress = { fraction ->
                        runOnUiThread { progressBar.progress = (fraction * 100).toInt() }
                    })
                    runOnUiThread {
                        statusView.text = "Done."
                        logView.text = "${record.name} · ${record.bytes} bytes · ${record.kind}"
                        progressBar.progress = 100
                    }
                }
            } catch (e: Exception) {
                runOnUiThread {
                    statusView.text = "Failed: ${e.message}"
                    logView.text = logView.text.toString() + "\n${e.javaClass.simpleName}: ${e.message}"
                }
            } finally {
                tmp.delete()
            }
        }
    }
}
