package app.smartexplorer.android.screen

import android.content.Context
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.projection.MediaProjection
import android.util.Log
import android.view.Surface
import app.smartexplorer.android.api.ScreenApi
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.NativeBridge
import app.smartexplorer.android.core.ScreenHostStart
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull

internal fun JsonObject.screenText(key: String): String? = (this[key] as? JsonPrimitive)?.contentOrNull

internal fun JsonObject.screenInt(key: String): Int = (this[key] as? JsonPrimitive)?.intOrNull ?: 0

internal fun JsonObject.screenLong(key: String): Long = (this[key] as? JsonPrimitive)?.longOrNull ?: 0

internal fun parseEncoderConfig(message: JsonObject): EncoderConfig = EncoderConfig(
    epoch = message.screenInt("epoch"),
    width = message.screenInt("width"),
    height = message.screenInt("height"),
    fps = message.screenInt("fps").coerceAtLeast(1),
    bitrate = message.screenLong("bitrate").coerceAtMost(Int.MAX_VALUE.toLong()).toInt(),
    profile = message.screenText("profile") ?: "high",
    hybrid = message["hybrid"] == JsonPrimitive(true),
    codec = message.screenText("codec") ?: "h264",
)

/** Per-session mutable state of [ScreenHostControl]. */
internal class HostSession(
    val start: ScreenHostStart,
    displaySize: () -> Pair<Int, Int>,
) {
    val lock = Any()
    val readyLock = Mutex()

    @Volatile var ended = false
    @Volatile var captureActive = true
    @Volatile var config: EncoderConfig? = null
    var encoder: ScreenEncoder? = null
    @Volatile var encoderToken: Any? = null
    @Volatile var encoderReadyToken: Any? = null
    var pendingCapture: Long? = null
    var frames: ScreenProjectionFrames? = null
    @Volatile var projection: MediaProjection? = null
    @Volatile var identity: ScreenProjectionIdentity? = null
    var display: VirtualDisplay? = null
    var synthetic: SyntheticSurfaceSource? = null
    var encoderRetirements = 0
    var pendingConfigStart = false
    val still = ScreenStillSource(start.session, displaySize) { buffer, length, generation ->
        if (ended || !captureActive || projection != null) {
            -1
        } else {
            NativeBridge.screenPushAdmitted(start.session, generation, buffer, 0, length, 0, FLAG_STILL)
        }
    }
}

/** Capture, encoder configuration, retirement, and MediaProjection readiness for [HostSession]. */
internal object ScreenHostCapture {
    private const val TAG = "SmartExplorerScreen"

    fun setCaptureActive(session: HostSession, active: Boolean, request: Long) {
        synchronized(session.lock) {
            if (session.ended) return
            session.captureActive = active
            session.still.setCaptureActive(active)
            if (!active) {
                session.pendingConfigStart = false
                session.pendingCapture = null
                session.display?.surface = null
                check(session.frames?.close() != false) { "Capturethread konnte nicht pausiert werden" }
                session.frames = null
                val source = session.synthetic
                val encoder = session.encoder
                if (source != null) {
                    session.synthetic = null
                    session.encoder = null
                    retireEncoder(session, source, encoder, null, null, null)
                } else {
                    encoder?.release()
                    session.encoder = null
                }
            }
            val packet = ByteBuffer.allocateDirect(9).order(ByteOrder.LITTLE_ENDIAN)
            packet.put(if (active) 1.toByte() else 0.toByte())
            packet.putLong(request)
            NativeBridge.screenPush(session.start.session, packet, 0, 9, 0, 0x20)
        }
    }

    fun applyConfig(
        app: Context,
        scope: CoroutineScope,
        session: HostSession,
        displaySize: () -> Pair<Int, Int>,
        onTeardown: (HostSession) -> Unit,
    ): Unit = synchronized(session.lock) {
        val config = session.config ?: return@synchronized
        val synthetic = session.start.source == "synthetic"
        val projection = session.projection
        val identity = session.identity
        if (session.ended || !session.captureActive || (!synthetic && projection == null)) return@synchronized
        if (!synthetic && (projection == null || identity?.matches(projection) != true)) return@synchronized
        if (session.encoderRetirements != 0) {
            session.pendingConfigStart = true
            return@synchronized
        }
        if (session.encoder != null || session.frames != null || session.synthetic != null) {
            session.encoderToken = null; session.encoderReadyToken = null; session.pendingCapture = null
            session.display?.surface = null
            check(session.frames?.close() != false) { "Alter Capturethread ist noch nicht beendet" }
            session.frames = null
            val oldSource = session.synthetic
            val oldEncoder = session.encoder
            session.synthetic = null; session.encoder = null
            if (oldSource != null) {
                session.pendingConfigStart = true
                retireEncoder(session, oldSource, oldEncoder, app, scope) {
                    applyConfig(app, scope, session, displaySize, onTeardown)
                }
                return@synchronized
            }
            oldEncoder?.release()
        }
        session.pendingConfigStart = false
        val epoch = config.epoch
        val budget = ScreenCaptureBudget.open(
            session.start.session,
            config.width,
            config.height,
            when {
                config.codec == "tiles" -> ScreenCaptureBudget.PROJECTION_TILES
                synthetic -> ScreenCaptureBudget.SYNTHETIC_SURFACE
                config.hybrid -> ScreenCaptureBudget.PROJECTION_HYBRID
                else -> ScreenCaptureBudget.PROJECTION_SURFACE
            },
        )
        if (config.codec == "tiles" && projection != null) {
            session.encoderToken = null; session.encoderReadyToken = null
            val frames = ScreenProjectionFrames(
                config.width,
                config.height,
                budget,
                { _, pixels -> captureCurrent(session, identity, epoch) && pushStill(session, config, pixels) },
                { reason -> encoderFailed(session, epoch, reason) },
            )
            session.display = try {
                attachSurface(app, session, config, frames.surface)
            } catch (error: Throwable) {
                closeFailedCapture(error, frames)
            }
            session.frames = frames
            session.encoder = null
            return@synchronized
        }
        val token = Any()
        session.encoderToken = token; session.encoderReadyToken = null
        val encoder = try {
            ScreenEncoder(config, budget) { buffer, offset, length, pts, key ->
                if (!captureCurrent(session, identity, epoch) || session.encoderToken !== token ||
                    (config.hybrid && session.encoderReadyToken !== token)
                ) {
                    return@ScreenEncoder -1
                }
                val flags = epochFlags(epoch) or
                    (if (key) FLAG_KEYFRAME else 0) or
                    (if (config.hybrid) 0x4 or (if (length == 20) 0x10 else 0) else 0)
                NativeBridge.screenPushAdmitted(session.start.session, budget.generation, buffer, offset, length, pts, flags)
            }
        } catch (e: RuntimeException) {
            Log.w(TAG, "Kodierer nicht gestartet: ${e.message}")
            encoderFailed(session, epoch, e.message ?: "MediaCodec-Konfiguration abgelehnt")
            return@synchronized
        }
        encoder.setFailureHandler { reason ->
            if (session.encoderToken === token && captureCurrent(session, identity, epoch)) {
                encoderFailed(session, epoch, reason)
            }
        }
        encoder.setNoticeHandler { name, detail ->
            if (session.encoderToken === token) {
                scope.launch {
                    try {
                        ScreenApi.parameterRefused(session.start.session, name, detail)
                    } catch (e: CoreException) {
                        Log.w(TAG, "Hinweis nicht gemeldet: ${e.message}")
                    }
                }
            }
        }
        val floor = encoder.lowestBitrate
        scope.launch {
            try {
                ScreenApi.rateFloor(session.start.session, epoch, floor)
            } catch (e: CoreException) {
                Log.w(TAG, "Mindestrate nicht gemeldet: ${e.message}")
            }
        }
        var newFrames: ScreenProjectionFrames? = null
        try {
            if (synthetic) {
                val lease = encoder.retainSurface()
                session.synthetic = try {
                    SyntheticSurfaceSource(encoder.surface, config.width, config.height, config.fps, lease)
                } catch (failure: Throwable) {
                    lease.close()
                    throw failure
                }
            } else if (projection != null) {
                val frames = if (config.hybrid) {
                    ScreenProjectionFrames(
                        config.width,
                        config.height,
                        budget,
                        { frame, pixels ->
                            captureCurrent(session, identity, epoch) &&
                                session.encoderToken === token &&
                                session.encoderReadyToken === token &&
                                encoder.queueRgba(pixels, frame)
                        },
                        { reason ->
                            if (session.encoderToken === token && captureCurrent(session, identity, epoch)) {
                                encoderFailed(session, epoch, reason)
                            }
                        },
                    )
                } else {
                    null
                }
                newFrames = frames
                val output = frames?.surface ?: encoder.surface
                session.display = attachSurface(app, session, config, output)
                session.frames = frames
            }
        } catch (error: Throwable) {
            closeFailedCapture(error, newFrames, encoder)
        }
        session.encoder = encoder
        if (projection != null && identity != null) {
            scope.launch { reportProjectionReady(session, identity, projection, displaySize, onTeardown) }
        }
    }

    fun retireEncoder(
        session: HostSession,
        source: SyntheticSurfaceSource?,
        encoder: ScreenEncoder?,
        app: Context? = null,
        scope: CoroutineScope? = null,
        onReadyToReapply: (() -> Unit)? = null,
    ) {
        if (source == null) {
            encoder?.release()
            return
        }
        checkNotNull(encoder) { "Syntheticquelle ohne ihren Encoder" }
        session.encoderRetirements++
        ScreenSyntheticRetirement.retireSynthetic(source, encoder) { result ->
            synchronized(session.lock) {
                session.encoderRetirements--
                val failure = result.exceptionOrNull()
                if (failure != null) {
                    session.pendingConfigStart = false
                    Log.e(TAG, "Syntheticbesitz bleibt bis zum tatsächlichen Ende gehalten", failure)
                    encoderFailed(session, session.config?.epoch ?: 0, "Syntheticabbau: ${failure.message}")
                } else if (session.encoderRetirements == 0 && session.pendingConfigStart && app != null && scope != null) {
                    session.pendingConfigStart = false
                    if (!session.ended && session.captureActive) {
                        try {
                            onReadyToReapply?.invoke()
                        } catch (error: RuntimeException) {
                            encoderFailed(
                                session,
                                session.config?.epoch ?: 0,
                                error.message ?: "Capturekonfiguration nach Abbau abgelehnt",
                            )
                        }
                    }
                }
            }
        }
    }

    suspend fun reportProjectionReady(
        host: HostSession,
        identity: ScreenProjectionIdentity,
        projection: MediaProjection,
        displaySize: () -> Pair<Int, Int>,
        onTeardown: (HostSession) -> Unit,
    ) {
        host.readyLock.withLock {
            if (host.identity !== identity || !identity.matches(projection) || host.ended) return@withLock
            val binding = synchronized(host.lock) {
                if (host.identity !== identity || !identity.matches(projection) || host.ended) {
                    null
                } else {
                    Triple(identity.size() ?: displaySize(), host.encoder, host.encoderToken)
                }
            } ?: return@withLock
            val actual = binding.second
            val best = ScreenEncoder.best() ?: ("mediacodec" to false)
            try {
                ScreenApi.ready(
                    host.start.session,
                    binding.first.first,
                    binding.first.second,
                    actual?.name ?: best.first,
                    actual?.hardware ?: best.second,
                    true,
                )
                synchronized(host.lock) {
                    if (
                        host.identity === identity && identity.matches(projection) && !host.ended &&
                        host.encoder === actual && host.encoderToken === binding.third && actual != null
                    ) {
                        host.encoderReadyToken = binding.third
                        if (host.captureActive) {
                            host.pendingCapture?.let { frame ->
                                host.frames?.let { frames ->
                                    host.pendingCapture = null
                                    frames.capture(frame)
                                }
                            }
                        }
                    }
                }
            } catch (_: CoreException) {
                onTeardown(host)
            }
        }
    }

    fun captureCurrent(session: HostSession, identity: ScreenProjectionIdentity?, epoch: Int): Boolean {
        if (session.ended || !session.captureActive || session.config?.epoch != epoch) return false
        if (session.start.source == "synthetic") return true
        val projection = session.projection ?: return false
        return session.identity === identity && identity?.matches(projection) == true
    }

    fun pushStill(session: HostSession, config: EncoderConfig, pixels: ScreenCaptureBuffer): Boolean {
        if (!captureCurrent(session, session.identity, config.epoch)) return false
        val total = Math.addExact(pixels.capacity, 8)
        return pixels.budget.buffer(ScreenCaptureBudget.TRANSPORT, total).use { packet ->
            packet.access { target ->
                target.putInt(config.width); target.putInt(config.height); pixels.access { target.put(it) }
                NativeBridge.screenPushAdmitted(
                    session.start.session,
                    pixels.budget.generation,
                    target,
                    0,
                    total,
                    0,
                    epochFlags(config.epoch) or FLAG_STILL,
                ) >= 0
            }
        }
    }

    fun encoderFailed(session: HostSession, epoch: Int, reason: String) {
        Log.w(TAG, "Kodierer ${session.start.session}: $reason")
        val bytes = reason.toByteArray(Charsets.UTF_8).take(4096).toByteArray()
        val packet = ByteBuffer.allocateDirect(bytes.size).put(bytes)
        NativeBridge.screenPush(session.start.session, packet, 0, bytes.size, 0, epochFlags(epoch) or 0x8)
    }

    private fun attachSurface(app: Context, session: HostSession, config: EncoderConfig, surface: Surface): VirtualDisplay {
        check(session.captureActive) { "Capture ist pausiert" }
        val dpi = app.resources.displayMetrics.densityDpi
        val display = session.display
        if (display != null) {
            display.resize(config.width, config.height, dpi)
            display.surface = surface
            return display
        }
        return checkNotNull(
            requireNotNull(session.projection).createVirtualDisplay(
                "se-screen-${session.start.session}",
                config.width,
                config.height,
                dpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                surface,
                null,
                null,
            ),
        ) {
            "Virtuelle Anzeige für die Bildschirmaufnahme konnte nicht erstellt werden"
        }
    }

    private fun closeFailedCapture(
        failure: Throwable,
        frames: ScreenProjectionFrames?,
        encoder: ScreenEncoder? = null,
    ): Nothing {
        var interrupted = failure is InterruptedException
        fun retainCleanupFailure(cleanup: Throwable) {
            if (cleanup is InterruptedException) interrupted = true
            if (cleanup !== failure) {
                try {
                    failure.addSuppressed(cleanup)
                } catch (_: Throwable) {
                    Unit
                }
            }
        }
        try {
            frames?.close()
        } catch (cleanup: Throwable) {
            retainCleanupFailure(cleanup)
        }
        try {
            encoder?.release()
        } catch (cleanup: Throwable) {
            retainCleanupFailure(cleanup)
        }
        if (interrupted) Thread.currentThread().interrupt()
        throw failure
    }
}
