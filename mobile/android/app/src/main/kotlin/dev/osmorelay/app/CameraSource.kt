package dev.osmorelay.app

import android.net.Uri

/**
 * Where files come from.
 *
 * Today this is the system file picker: shoot on the Osmo, pull the clips
 * into the phone with DJI Mimo, then hand them to this app. A DJI Mobile SDK
 * source would implement this same interface and pull straight from the
 * camera — see mobile/android/README.md for why it is a separate step
 * (developer account, SDK download, real hardware to test against).
 */
interface CameraSource {
    data class Clip(val name: String, val size: Long, val lastModified: Long, val uri: Uri)

    fun displayName(): String
}
