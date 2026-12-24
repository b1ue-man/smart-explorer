package app.smartexplorer.android.api

import app.smartexplorer.android.screen.ScreenFrameLimits
import app.smartexplorer.android.screen.ScreenIconRef
import kotlinx.serialization.Serializable

const val ACCESSIBILITY_ON = "on"
const val ACCESSIBILITY_OFF = "off"

/** „Eingeschränkte Einstellungen“ block the switch (sideloaded app, Android 13+). */
const val ACCESSIBILITY_RESTRICTED = "restricted"

/** Native-derived limits for live product byte buffers, separate from codec-owned memory. */
@Serializable
data class ScreenBufferBudget(
    val workingBytes: Long,
    val imageBytes: Int,
    val recordBytes: Int,
    val packetBytes: Int,
    val pullBytes: Int,
    val legacy: Boolean = false,
    val recordOverheadBytes: Int = 1099,
    val boundedLegacy: Boolean = false,
) {
    private fun boundedOwners() = !legacy || boundedLegacy || workingBytes < 512L * 1024 * 1024

    init {
        require(workingBytes in 32..512L * 1024 * 1024 && imageBytes in 1..64 * 1024 * 1024)
        require(!boundedLegacy || legacy)
        require(imageBytes.toLong() * (if (boundedOwners()) 24 else 8) <= workingBytes && recordBytes in 1..16 * 1024 * 1024)
        require(packetBytes >= imageBytes && pullBytes.toLong() == maxOf(imageBytes, recordBytes).toLong() + 32)
        require(recordOverheadBytes >= 1099)
        if (boundedOwners()) {
            require(imageBytes.toLong() * 20 + (recordBytes.toLong() + recordOverheadBytes) * 32 + (packetBytes - imageBytes) <= workingBytes)
        }
    }

    fun checkedBytes(width: Int, height: Int): Int =
        ScreenFrameLimits.checkedBytes(width, height).also { require(it <= imageBytes) }

    /**
     * Thirteen image owners remain outside the single CPU scaler: native tiles/queue (4), pull (1),
     * decoder (3), Full/Preview snapshots (2), one posted snapshot (1), and running/next
     * ScaleRequest sources (2). Result bitmaps, source/target arrays and filter rows lease this
     * remainder. An explicitly admitted v1 receiver uses the same bounded owner ledger.
     */
    fun scalingBytes(): Long = if (!boundedOwners()) {
        512L * 1024 * 1024
    } else {
        workingBytes - imageBytes.toLong() * 13 - (recordBytes.toLong() + recordOverheadBytes) * 32 - (packetBytes - imageBytes)
    }

    companion object {
        val LEGACY = ScreenBufferBudget(
            512L * 1024 * 1024,
            4096 * 2304 * 4,
            16 * 1024 * 1024,
            64 * 1024 * 1024,
            4096 * 2304 * 4 + 32,
            true,
        )
    }
}

/** What the app reports and the core keeps (`screen.hostPrereqs`). */
@Serializable
data class ScreenPrereqs(
    val accessibility: String = ACCESSIBILITY_OFF,
    val usageAccess: Boolean = false,
    val appWindowCapture: Boolean = false,
)

/** One encoder of MediaCodec: H.264 with [profile] `cb` or `high`, HEVC and AV1 4:2:0 with `main` ([codec] names which). */
@Serializable
data class ScreenEncoderOffer(
    val profile: String,
    val hardware: Boolean,
    val maxWidth: Int? = null,
    val maxHeight: Int? = null,
    val maxMacroblocks: Long? = null,
    val maxMacroblocksPerSecond: Long? = null,
    val codec: String = "h264",
)

/** A running app as the viewer's window list shows it. */
@Serializable
data class ScreenAppEntry(val packageName: String, val label: String, val icon: ScreenIconRef? = null)

/** One host session (`screen.hostSessions`). */
@Serializable
data class ScreenHostSession(
    val session: Long,
    /** Actual system-selected capture has no verifiable package identity. */
    val source: String = "",
    val requestedSource: String = "",
    val still: Boolean = false,
    val viewerName: String = "",
    val viewerDeviceId: String = "",
    /** `consent`, `streaming` or `ended`. */
    val state: String = "",
    val width: Int = 0,
    val height: Int = 0,
    val encoder: String = "",
    val projection: Boolean = false,
)

@Serializable
data class ScreenHostSessions(val sessions: List<ScreenHostSession> = emptyList())

/** One device the viewer can open (`screen.devices`); `null` fields are not known yet. */
@Serializable
data class ScreenDevice(
    /** `direct` or `room`. */
    val relation: String,
    val relationId: String,
    val deviceId: String,
    val name: String = "",
    val roomId: String? = null,
    val roomName: String? = null,
    val online: Boolean = false,
    val supported: Boolean? = null,
    /** `off`, `ask` or `allow` after a probe. */
    val view: String? = null,
    val control: String? = null,
)

@Serializable
data class ScreenDevices(val devices: List<ScreenDevice> = emptyList())

@Serializable
data class ScreenMonitor(
    val id: String,
    val name: String = "",
    val x: Int = 0,
    val y: Int = 0,
    val width: Int = 0,
    val height: Int = 0,
    val primary: Boolean = false,
)

/** What the host can inject (`InputCapabilities`): [actions] are system actions, [toolbarKeys] HID usages. */
@Serializable
data class ScreenInputCaps(
    val pointer: Boolean = false,
    val keyboard: Boolean = false,
    val text: Boolean = false,
    val touch: Boolean = false,
    val actions: List<String> = emptyList(),
    val toolbarKeys: List<Int> = emptyList(),
)

/** `screen.probe`: rights and abilities of a device. */
@Serializable
data class ScreenProbe(
    val device: String = "",
    val supported: Boolean = false,
    val platform: String? = null,
    val view: String = "off",
    val control: String = "off",
    val monitors: List<ScreenMonitor> = emptyList(),
    val input: ScreenInputCaps = ScreenInputCaps(),
    val limits: List<String> = emptyList(),
)

@Serializable
data class ScreenWindow(
    val id: String,
    val title: String = "",
    val app: String = "",
    val minimized: Boolean = false,
    val focused: Boolean = false,
    val appId: String? = null,
    val icon: ScreenIconRef? = null,
)

@Serializable
data class ScreenApp(val appId: String, val name: String = "", val icon: ScreenIconRef? = null)

/** `screen.windows` and the `windows` event. */
@Serializable
data class ScreenWindows(
    val windows: List<ScreenWindow> = emptyList(),
    val apps: List<ScreenApp> = emptyList(),
    val listSource: String = "",
    val limits: List<String> = emptyList(),
)

/** One decoder of this phone offered to the host (`decoders` of `screen.viewOpen`). */
@Serializable
data class DecoderOffer(
    /** `h264`, `hevc`, `av1` or `tiles`. */
    val codec: String,
    /** `cb` or `high` for H.264, `main` for HEVC and AV1 (4:2:0). */
    val profile: String? = null,
    val hardware: Boolean = false,
    val maxWidth: Int? = null,
    val maxHeight: Int? = null,
    val pixelAccess: Boolean = false,
    val maxMacroblocks: Long? = null,
    val maxMacroblocksPerSecond: Long? = null,
)
