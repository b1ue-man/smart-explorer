package app.smartexplorer.android.api

import app.smartexplorer.android.core.Core
import app.smartexplorer.android.screen.AppIcons
import app.smartexplorer.android.screen.ScreenFrameLimits
import app.smartexplorer.android.screen.ScreenIconRef
import app.smartexplorer.android.screen.ScreenIconReply
import app.smartexplorer.android.screen.ScreenIconRequest
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

// This phone as screen host (plan 2026-10-17, SCR-M8; api.md „screen.host*“) and screen viewer
// (SCR-M9, `screen.devices` … `screen.viewClose`). DTO types live in `ScreenModels.kt`.

/** Suspending wrappers of `screen.host*` and `screen.view*`; every call throws `CoreException` on errors. */
object ScreenApi {
    /** Registers the app as host and stores what it reports; `null` fields stay as they are. */
    suspend fun prereqs(
        accessibility: String? = null,
        usageAccess: Boolean? = null,
        appWindowCapture: Boolean? = null,
        display: Pair<Int, Int>? = null,
        encoders: List<ScreenEncoderOffer>? = null,
        apps: List<ScreenAppEntry>? = null,
    ): ScreenPrereqs = Core.request<ScreenPrereqs>(
        "screen.hostPrereqs",
        buildJsonObject {
            put("workingBytes", ScreenFrameLimits.workingBytes())
            accessibility?.let { put("accessibility", it) }
            usageAccess?.let { put("usageAccess", it) }
            appWindowCapture?.let { put("appWindowCapture", it) }
            display?.let { (width, height) ->
                put(
                    "display",
                    buildJsonObject {
                        put("width", width)
                        put("height", height)
                    },
                )
            }
            encoders?.let { list ->
                put(
                    "encoders",
                    JsonArray(
                        list.map {
                            buildJsonObject {
                                put("codec", it.codec)
                                put("profile", it.profile)
                                put("hardware", it.hardware)
                                it.maxWidth?.let { value -> put("maxWidth", value) }
                                it.maxHeight?.let { value -> put("maxHeight", value) }
                                it.maxMacroblocks?.let { value -> put("maxMacroblocks", value) }
                                it.maxMacroblocksPerSecond?.let { value -> put("maxMacroblocksPerSecond", value) }
                            }
                        },
                    ),
                )
            }
            apps?.let { list ->
                put(
                    "apps",
                    JsonArray(
                        list.map {
                            buildJsonObject {
                                put("package", it.packageName)
                                put("label", it.label)
                                it.icon?.let { icon ->
                                    put("icon", Core.json.encodeToJsonElement(ScreenIconRef.serializer(), icon))
                                    AppIcons.contentFor(icon)?.let { content -> put("iconPngBase64", content.pngBase64) }
                                }
                            }
                        },
                    ),
                )
            }
        },
    )

    suspend fun sessions(): List<ScreenHostSession> = Core.request<ScreenHostSessions>("screen.hostSessions").sessions

    /** Ends [session], or every session when it is `null` (the host user's „Beenden“). */
    suspend fun stop(session: Long?): Int {
        val args: JsonObject = buildJsonObject {
            if (session == null) put("session", "all") else put("session", session)
        }
        val answer = Core.call("screen.hostStop", args) as? JsonObject
        return answer?.get("stopped")?.toString()?.toIntOrNull() ?: 0
    }

    /** The app captures [session] at [width]×[height]; [projection] after the system dialog. */
    suspend fun ready(session: Long, width: Int, height: Int, encoder: String, hardware: Boolean, projection: Boolean) {
        Core.call(
            "screen.hostReady",
            buildJsonObject {
                put("session", session)
                put("width", width)
                put("height", height)
                put("encoder", encoder)
                put("hardware", hardware)
                put("projection", projection)
            },
        )
    }

    /** The encoder of [epoch] runs at no less than [bps] bit/s (its MediaCodec range): the core tells the viewer when that is above the rate it asked for. */
    suspend fun rateFloor(session: Long, epoch: Int, bps: Int) {
        Core.call("screen.hostNotice", buildJsonObject {
            put("session", session)
            put("epoch", epoch)
            put("rateFloor", bps)
        })
    }

    /** The encoder refused the parameter [name] ([detail]: its message); the encoder keeps running, the viewer hears it. */
    suspend fun parameterRefused(session: Long, name: String, detail: String) {
        Core.call("screen.hostNotice", buildJsonObject {
            put("session", session)
            put("parameter", name)
            put("detail", detail)
        })
    }

    /**
     * The app finished input batch [batch] of [session] (its `batch`; 0: an older core named none): performed, or
     * not performed with [kind] (`gesture` cancelled, `text` or `action` refused, no answer in time: `timeout`,
     * `button`, `secret`, `field`); a refusal reaches the viewer as a notice, the batch number the session's input
     * receipts (round 12 rest).
     */
    suspend fun inputSettled(session: Long, batch: Long, kind: String?) {
        Core.call("screen.hostNotice", buildJsonObject {
            put("session", session)
            if (batch > 0L) put("inputBatch", batch)
            if (kind != null) put("inputRefused", kind)
        })
    }

    /** The app ended [session]: `consent_denied`, `host_locked`, `host_stopped`, `capture_failed`. */
    suspend fun ended(session: Long, reason: String) {
        Core.call(
            "screen.hostEnded",
            buildJsonObject {
                put("session", session)
                put("reason", reason)
            },
        )
    }

    // --- This phone as screen viewer (SCR-M9) ---

    private fun targetArgs(relation: String, relationId: String, deviceId: String?) = buildJsonObject {
        put("relation", relation)
        put("relationId", relationId)
        if (deviceId != null) put("deviceId", deviceId)
    }

    /** The Direct devices and room members; [roomId] limits it to one room. */
    suspend fun devices(roomId: String? = null): List<ScreenDevice> = Core.request<ScreenDevices>(
        "screen.devices",
        buildJsonObject { if (roomId != null) put("roomId", roomId) },
    ).devices

    suspend fun probe(relation: String, relationId: String, deviceId: String?): ScreenProbe =
        Core.request("screen.probe", targetArgs(relation, relationId, deviceId))

    suspend fun windows(relation: String, relationId: String, deviceId: String?): ScreenWindows =
        Core.request("screen.windows", targetArgs(relation, relationId, deviceId))

    suspend fun icon(relation: String, relationId: String, deviceId: String?, request: ScreenIconRequest): ScreenIconReply? =
        Core.request("screen.icon", buildJsonObject {
            put("relation", relation); put("relationId", relationId)
            if (deviceId != null) put("deviceId", deviceId)
            put("request", Core.json.encodeToJsonElement(ScreenIconRequest.serializer(), request))
        })

    suspend fun viewIcon(session: Long, request: ScreenIconRequest): ScreenIconReply? =
        Core.request("screen.viewIcon", buildJsonObject {
            put("session", session)
            put("request", Core.json.encodeToJsonElement(ScreenIconRequest.serializer(), request))
        })

    /** Opens a session ([mode] `view`, `control` or `preview`); its progress comes as events. */
    suspend fun viewOpen(
        relation: String,
        relationId: String,
        deviceId: String?,
        mode: String,
        source: String?,
        decoders: List<DecoderOffer>,
        displayWidth: Int,
        displayHeight: Int,
        maxFps: Int,
        rendererLimit: Pair<Int, Int>? = null,
        expectedNodeId: String? = null,
        maxRate: Long? = null,
        /** „Codec“ of the viewer: `h264`, `hevc`, `av1` or `lossless`; `null` or `auto` leaves the choice to the negotiation. */
        codec: String? = null,
        /** „Dekodierer“: `hardware` or `software`; `null` or `auto` is automatic. */
        decoder: String? = null,
        /** „Monitor“ and „Auflösung“ (P5/P9): `virtualDisplay`, `virtualWidth`, `virtualHeight`. */
        display: app.smartexplorer.android.ui.screen.ViewerDisplayChoice? = null,
        /** „Übertragung“ (user 2026-11-25): `realtime` or `reliable`; `null` is the host's default `realtime`. */
        delivery: String? = null,
    ): Long {
        val args = buildJsonObject {
            put("relation", relation)
            put("relationId", relationId)
            if (deviceId != null) put("deviceId", deviceId)
            put("mode", mode)
            put("workingBytes", ScreenFrameLimits.workingBytes())
            expectedNodeId?.let { put("expectedNodeId", it) }
            maxRate?.let { put("maxRate", it) }
            codec?.takeIf { it != "auto" }?.let { put("codec", it) }
            decoder?.takeIf { it != "auto" }?.let { put("decoder", it) }
            delivery?.let { put("delivery", it) }
            display?.let { choice ->
                put("virtualDisplay", choice.wish)
                if (choice.width != null && choice.height != null) {
                    put("virtualWidth", choice.width)
                    put("virtualHeight", choice.height)
                }
            }
            if (source != null) put("source", source)
            putJsonArray("decoders") {
                decoders.forEach { offer ->
                    add(Core.json.encodeToJsonElement(DecoderOffer.serializer(), offer))
                }
            }
            put("displayWidth", displayWidth)
            put("displayHeight", displayHeight)
            put("maxFps", maxFps)
            rendererLimit?.let { (width, height) ->
                put("textureWidth", width)
                put("textureHeight", height)
            }
        }
        val answer = Core.call("screen.viewOpen", args) as? JsonObject
        return answer?.get("session")?.toString()?.toLongOrNull() ?: 0L
    }

    /** `preview` or `full`; the other fields keep the host's choice when `null`. `maxRate` (bit/s) is the highest data rate of this viewer: 0 is automatic, `null` leaves it as it is. */
    suspend fun viewSetMode(
        session: Long,
        mode: String,
        source: String? = null,
        width: Int? = null,
        height: Int? = null,
        fps: Int? = null,
        sharpness: Boolean = false,
        lossless: Boolean = false,
        maxRate: Long? = null,
        fallback: Boolean = false,
    ) {
        Core.call(
            "screen.viewSetMode",
            buildJsonObject {
                put("session", session)
                put("mode", mode)
                if (source != null) put("source", source)
                if (width != null && height != null) {
                    put("width", width)
                    put("height", height)
                }
                if (fps != null) put("fps", fps)
                put("sharpness", sharpness)
                put("lossless", lossless)
                // The `lossless` is only the app's automatic fallback (round 11, N2).
                if (fallback) put("fallback", true)
                maxRate?.let { put("maxRate", it) }
            },
        )
    }

    /** Sends input events (the serde form of the core's `InputEvent`); the answer is the count. */
    suspend fun viewVisibility(session: Long, report: JsonObject) {
        Core.call("screen.viewVisibility", buildJsonObject {
            put("session", session)
            put("report", report)
        })
    }

    suspend fun viewInput(session: Long, events: List<JsonObject>): Int {
        val args = buildJsonObject {
            put("session", session)
            put("events", JsonArray(events))
        }
        val answer = Core.call("screen.viewInput", args) as? JsonObject
        return answer?.get("sent")?.toString()?.toIntOrNull() ?: 0
    }

    /** `take` or `release` the control of the device. */
    suspend fun viewControl(session: Long, action: String) {
        Core.call("screen.viewControl", buildJsonObject { put("session", session); put("action", action) })
    }

    /** Asks for the window list; it comes as a `windows` event. */
    suspend fun viewListWindows(session: Long) {
        Core.call("screen.viewListWindows", buildJsonObject { put("session", session) })
    }

    /** The decoder failed: one key frame request. */
    suspend fun viewKeyframe(session: Long) {
        Core.call("screen.viewKeyframe", buildJsonObject { put("session", session) })
    }

    /**
     * „Übertragung“ ([delivery] `realtime` or `reliable`) changed in the running session; `false` when the host does not
     * take it (an older version, or before its first statistics): the choice then applies from the next session on.
     */
    suspend fun viewSetDelivery(session: Long, delivery: String): Boolean {
        val answer = Core.call("screen.viewSetDelivery", buildJsonObject {
            put("session", session)
            put("delivery", delivery)
        }) as? JsonObject
        return (answer?.get("switched") as? JsonPrimitive)?.content == "true"
    }

    /** „Neu messen“: the host measures the line again; `false` when it does not take it (same condition as [viewSetDelivery]). */
    suspend fun viewRemeasure(session: Long): Boolean {
        val answer = Core.call("screen.viewRemeasure", buildJsonObject { put("session", session) }) as? JsonObject
        return (answer?.get("sent") as? JsonPrimitive)?.content == "true"
    }

    /** Ends the session; closing twice is fine. */
    suspend fun viewPresented(session: Long, gopId: Long, frameId: Long) {
        Core.call("screen.viewPresented", buildJsonObject {
            put("session", session)
            put("gopId", gopId)
            put("frameId", frameId)
        })
    }

    suspend fun viewClose(session: Long) {
        Core.call("screen.viewClose", buildJsonObject { put("session", session) })
    }
}
