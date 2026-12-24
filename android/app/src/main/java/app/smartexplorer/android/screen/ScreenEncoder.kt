package app.smartexplorer.android.screen

import android.media.MediaCodec
import android.os.Bundle
import android.util.Log
import android.view.Surface
import app.smartexplorer.android.api.ScreenEncoderOffer
import java.nio.ByteBuffer
import kotlin.concurrent.thread

/** Where encoded pictures go: the core (`NativeBridge.screenPush`) or a test. */
internal fun interface PictureSink {
    /** One access unit in Annex B form, `length` bytes of [data] from `offset`; returns the push code. */
    fun push(data: ByteBuffer, offset: Int, length: Int, ptsUs: Long, keyframe: Boolean): Int
}

/** What `configure` of the core asks for (C2: one encoder per picture group of the pipeline). */
internal data class EncoderConfig(
    val epoch: Int,
    val width: Int,
    val height: Int,
    val fps: Int,
    val bitrate: Int,
    /** `cb` or `high` for H.264, `main` for HEVC and AV1. */
    val profile: String,
    val hybrid: Boolean = false,
    val codec: String = "h264",
)

/**
 * H.264, HEVC and AV1 of this phone as screen host (C2 Android, B-26): the MediaCodec encoder with
 * an input surface that the virtual display of MediaProjection or the test picture draws into.
 * Selection and capability negotiation live in [ScreenEncoderSelection]. Nothing of a picture is logged.
 */
internal class ScreenEncoder(
    private val config: EncoderConfig,
    private val budget: ScreenCaptureBudget,
    private val sink: PictureSink,
) {
    // All allocating bookkeeping precedes the first platform/native resource.
    private val construction = ScreenCaptureConstruction<MediaCodec, Surface>({ it.release() }, { it.release() })
    private val surfaceOwners = ScreenSurfaceOwners()
    private val surfaceLease: ScreenCaptureLease?
    private val codec: MediaCodec
    private val inputSurface: Surface?
    val surface: Surface get() = inputSurface ?: error("RGBA encoder has no input surface")
    val name: String
    val hardware: Boolean

    private val codecLock = Any()
    @Volatile
    private var running = true
    @Volatile
    private var released = false
    @Volatile private var failureHandler: ((String) -> Unit)? = null
    @Volatile private var lastFailure: String? = null
    fun setFailureHandler(handler: (String) -> Unit) {
        failureHandler = handler
        lastFailure?.let(handler)
    }

    /** A parameter MediaCodec refused (its key, its message): the encoder keeps running at the values before. */
    @Volatile private var noticeHandler: ((String, String) -> Unit)? = null
    fun setNoticeHandler(handler: (String, String) -> Unit) {
        noticeHandler = handler
    }

    private val pending = ScreenCaptureInputs<ScreenCaptureBuffer>()
    @Volatile private var forceKeyframe = true
    private var lastPixels: ScreenCaptureBuffer? = null
    private var lastCapturePts = 0L
    private fun nextCapturePts(): Long = maxOf(System.nanoTime() / 1000, Math.addExact(lastCapturePts, 1)).also { lastCapturePts = it }
    private var waitingKeyframe = true
    private var lastSyncRequestNs = 0L
    private lateinit var bitrateRange: android.util.Range<Int>
    private var codecConfig: ScreenCaptureBuffer? = null
    private var joined: ScreenCaptureBuffer? = null
    private val drain: Thread
    private val admission: ScreenCodecLatency.EncoderAdmission
    private val accessUnits: ScreenCodecLatency.AccessUnits

    init {
        try {
            surfaceLease = construction.ownClaim(
                if (!config.hybrid) {
                    budget.claim(
                        ScreenCaptureBudget.NATIVE_SURFACE,
                        ScreenFrameLimits.checkedBytes(config.width, config.height).toLong(),
                    )
                } else {
                    null
                },
            )
            val opened = ScreenEncoderSelection.open(config, construction)
            codec = opened.first
            bitrateRange = opened.third
            val info = opened.second
            name = info.name
            admission = ScreenCodecLatency.EncoderAdmission(name)
            accessUnits = ScreenCodecLatency.AccessUnits(name, MAX_ACCESS_UNIT) { size ->
                budget.buffer(ScreenCaptureBudget.CODEC_OUTPUT, size)
            }
            hardware = info.isHardwareAccelerated
            inputSurface = construction.ownSurface(if (config.hybrid) null else codec.createInputSurface())
            codec.start()
            drain = thread(start = false, name = "screen-encoder", isDaemon = true) {
                if (construction.enterRuntime()) {
                    try {
                        drainLoop()
                    } catch (e: RuntimeException) {
                        running = false
                        val reason = if (e is ScreenCodecLatency.Unavailable) {
                            e.message.orEmpty()
                        } else {
                            "MediaCodec-Ausgabe ($name): ${e.message ?: e.javaClass.simpleName}"
                        }
                        lastFailure = reason
                        failureHandler?.invoke(reason)
                        Log.w(TAG, reason)
                    } finally {
                        finishResources()
                    }
                }
            }
            drain.start()
        } catch (failure: Throwable) {
            running = false
            construction.abort(failure)
        }
    }

    /** Register before starting a Canvas producer, including spontaneous drain failure. */
    fun retainSurface(): ScreenCaptureLease = surfaceOwners.retain(checkNotNull(surfaceLease)) { running }

    fun requestKeyFrame() {
        forceKeyframe = true
        parameters(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME) { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) }
    }

    /** The lowest bit rate this encoder runs at: a lower rate asked of it is raised to this one (its MediaCodec range). */
    val lowestBitrate: Int get() = bitrateRange.lower

    fun setBitrate(bps: Int) = parameters(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE) {
        putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, bps.coerceIn(bitrateRange.lower, bitrateRange.upper))
    }

    private fun parameters(name: String, fill: Bundle.() -> Unit) {
        synchronized(codecLock) {
            if (!running || released) return
            try {
                codec.setParameters(Bundle().apply(fill))
            } catch (e: RuntimeException) {
                Log.w(TAG, "Kodiererparameter nicht gesetzt: ${e.message}")
                noticeHandler?.invoke(name, e.message ?: e.javaClass.simpleName)
            }
        }
    }

    fun release() {
        surfaceOwners.beginRelease()
        running = false
        if (!config.hybrid) {
            synchronized(codecLock) {
                if (!released) {
                    try {
                        codec.signalEndOfInputStream()
                    } catch (_: IllegalStateException) {
                        // Already stopped.
                    }
                }
            }
        }
        if (Thread.currentThread() !== drain) drain.join(DRAIN_JOIN_MS)
        if (drain.isAlive) {
            synchronized(codecLock) {
                if (!released) {
                    try {
                        codec.stop()
                    } catch (_: IllegalStateException) {
                        // Already stopped.
                    }
                }
            }
            if (Thread.currentThread() !== drain) drain.join(DRAIN_JOIN_MS)
        }
        if (drain.isAlive) {
            Log.w(TAG, "MediaCodec-Ausgabethread ($name) läuft nach Stopp-Wartezeit weiter; Freigabe erfolgt beim Threadende")
        }
    }

    @Synchronized
    private fun finishResources() {
        surfaceOwners.awaitEnded()
        try {
            synchronized(codecLock) {
                if (!released) {
                    released = true
                    codec.release()
                }
            }
        } finally {
            inputSurface?.release()
            pending.clear()
            lastPixels?.close(); lastPixels = null
            codecConfig?.close(); codecConfig = null; joined?.close(); joined = null
            accessUnits.clear(); surfaceLease?.close()
        }
    }

    private fun drainLoop() {
        val info = MediaCodec.BufferInfo()
        while (running) {
            if (config.hybrid) admission.checkProgress()
            val index = try {
                codec.dequeueOutputBuffer(info, DEQUEUE_TIMEOUT_US)
            } catch (e: IllegalStateException) {
                if (running) throw e else return
            }
            if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                val output = codec.outputFormat
                if (config.hybrid) ScreenCodecLatency.encoderFormat(name, output)
                val sps = output.getByteBuffer("csd-0")
                val pps = if (config.codec == ScreenEncoderCodecs.H264) output.getByteBuffer("csd-1") else null
                if (sps != null) {
                    val a = if (config.codec == ScreenEncoderCodecs.AV1) ScreenEncoderCodecs.av1ConfigObus(sps) else sps.duplicate()
                    val b = pps?.duplicate()
                    val configBytes = Math.addExact(a.remaining(), b?.remaining() ?: 0)
                    require(configBytes <= MAX_ACCESS_UNIT) { "MediaCodec-Parameter überschreiten das AU-Budget" }
                    if (configBytes > 0 || config.codec != ScreenEncoderCodecs.AV1) {
                        replaceHeaders(configBytes) { target ->
                            target.put(a)
                            if (b != null) target.put(b)
                        }
                    }
                }
            }
            if (index < 0) continue
            try {
                val buffer = codec.getOutputBuffer(index) ?: continue
                deliver(buffer, info)
            } finally {
                codec.releaseOutputBuffer(index, false)
            }
            if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) {
                if (config.hybrid && running) {
                    throw ScreenCodecLatency.Unavailable(name, "unerwartetes Encoder-EOS beendet die Capturereferenz")
                }
                return
            }
        }
    }

    private fun deliver(buffer: ByteBuffer, info: MediaCodec.BufferInfo) {
        if (info.size <= 0) return
        require(info.offset >= 0 && info.size <= MAX_ACCESS_UNIT && info.offset.toLong() + info.size <= buffer.capacity()) {
            "Ungültiger MediaCodec-Ausgabebereich"
        }
        if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) {
            val whole = buffer.duplicate().apply { position(info.offset); limit(info.offset + info.size) }
            val headers = if (config.codec == ScreenEncoderCodecs.AV1) ScreenEncoderCodecs.av1ConfigObus(whole) else whole
            if (headers.hasRemaining() || config.codec != ScreenEncoderCodecs.AV1) {
                replaceHeaders(headers.remaining()) { target -> target.put(headers) }
            }
            return
        }
        val complete = accessUnits.complete(buffer, info) ?: return
        try {
            deliverComplete(complete.buffer, complete.info)
        } finally {
            complete.owner?.close()
        }
    }

    private fun deliverComplete(buffer: ByteBuffer, info: MediaCodec.BufferInfo) {
        val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
        if (key) {
            val unit = buffer.duplicate().apply { position(info.offset); limit(info.offset + info.size) }.slice()
            require(ScreenEncoderCodecs.isKeyUnit(config.codec, unit)) { "Schlüsselbild enthält kein IDR" }
            if (codecConfig == null) validateHeaders(unit)
        }
        if (config.hybrid) admission.output(info.presentationTimeUs, pending.peek(info.presentationTimeUs)?.frameId)
        if (waitingKeyframe && !key) {
            if (config.hybrid) {
                pending.take(info.presentationTimeUs)?.close()
                throw IllegalStateException("MediaCodec lieferte kein IDR für die erste Capturereferenz")
            }
            val nowNs = System.nanoTime()
            if (nowNs - lastSyncRequestNs >= SYNC_RETRY_NS) {
                lastSyncRequestNs = nowNs
                requestKeyFrame()
            }
            return
        }
        if (key) {
            waitingKeyframe = false
            forceKeyframe = false
        }
        val stored = codecConfig
        val unit = buffer.duplicate().apply { limit(info.offset + info.size); position(info.offset) }
        val at = if (!key || stored == null) null else ScreenEncoderCodecs.configOffset(this.config.codec, unit)
        if (at == null || stored == null) {
            push(buffer, info.offset, info.size, info.presentationTimeUs, key)
            return
        }
        val total = Math.addExact(stored.capacity, info.size)
        require(total <= MAX_ACCESS_UNIT) { "Schlüsselbild mit Parametern größer als 16 MiB" }
        val output = joined?.takeIf { it.capacity >= total }
            ?: budget.buffer(ScreenCaptureBudget.CODEC_OUTPUT, total).also {
                joined?.close()
                joined = it
            }
        output.access { target ->
            target.put(unit.duplicate().apply { limit(position() + at) })
            stored.access { target.put(it) }
            target.put(unit.duplicate().apply { position(position() + at) })
            push(target, 0, total, info.presentationTimeUs, true)
        }
    }

    private fun replaceHeaders(length: Int, fill: (ByteBuffer) -> Unit) {
        val next = budget.buffer(ScreenCaptureBudget.CODEC_OUTPUT, length)
        try {
            next.access { target ->
                fill(target)
                target.flip()
                validateHeaders(target, spliceable = true)
            }
        } catch (error: Throwable) {
            next.close()
            throw error
        }
        val previous = codecConfig
        codecConfig = next
        previous?.close()
    }

    private fun nal(bytes: ByteBuffer, kind: Int): Int? {
        var at = 0
        while (at + 3 < bytes.limit()) {
            if (
                bytes.get(at) == 0.toByte() &&
                bytes.get(at + 1) == 0.toByte() &&
                bytes.get(at + 2) == 1.toByte() &&
                bytes.get(at + 3).toInt() and 31 == kind
            ) {
                return at + 3
            }
            at++
        }
        return null
    }

    private fun validateHeaders(bytes: ByteBuffer, spliceable: Boolean = false) {
        if (config.codec != ScreenEncoderCodecs.H264) {
            require(ScreenEncoderCodecs.hasParameterSets(config.codec, bytes, spliceable)) {
                "${config.codec}-Strom ohne vollständige Parametersätze"
            }
            Log.i(TAG, "${config.codec}-Parametersätze erkannt (${bytes.limit()} Bytes)")
            return
        }
        budget.claim(ScreenCaptureBudget.METADATA, 131_080).use {
            ScreenFrameLimits.checkAvc(bytes, 0, bytes.limit(), config.width, config.height, null)
        }
        val sps = nal(bytes, 7) ?: error("H.264 ohne Annex-B-SPS")
        require(sps + 3 < bytes.limit())
        val profile = bytes.get(sps + 1).toInt() and 255
        val constraints = bytes.get(sps + 2).toInt() and 255
        val cb = profile == 66 && constraints and 0x40 != 0
        require(if (config.profile == "cb") cb else profile == 100 || cb) {
            "MediaCodec lieferte ein nicht ausgehandeltes H.264-Profil"
        }
        Log.i(TAG, "Tatsächliches H.264-Profil=$profile Einschränkungen=$constraints Level=${bytes.get(sps + 3).toInt() and 255}")
    }

    /** One request, one encoder input and the exact RGBA reference of that input. */
    @Synchronized
    fun queueRgba(rgba: ScreenCaptureBuffer, frameId: Long): Boolean {
        if (!config.hybrid || !running || released || pending.isPending()) return false
        require(rgba.capacity.toLong() == config.width.toLong() * config.height * 4 && rgba.budget === budget)
        if (!forceKeyframe && lastPixels?.samePixels(rgba) == true) {
            val pts = nextCapturePts()
            budget.buffer(ScreenCaptureBudget.TRANSPORT, 20).use { packet ->
                packet.access { target ->
                    target.putInt(config.width); target.putInt(config.height); target.putLong(frameId); target.putInt(0)
                    check(sink.push(target, 0, 20, pts, false) >= 0)
                }
            }
            return true
        }
        var index = -1
        repeat(100) { if (index < 0 && running && !released) index = codec.dequeueInputBuffer(10_000) }
        if (index < 0) return false
        val image = codec.getInputImage(index) ?: error("Kodierer bietet kein beschreibbares YUV-Bild")
        val planes = image.planes
        require(planes.size == 3 && image.cropRect.width() == config.width && image.cropRect.height() == config.height)
        val crop = image.cropRect
        fun plane(at: Int) = ScreenPlane(planes[at].buffer, planes[at].rowStride, planes[at].pixelStride)
        rgba.access { pixels ->
            ScreenRgbaPlanes.rgbaToYuv420(pixels, config.width, config.height, plane(0), plane(1), plane(2), crop.left, crop.top)
        }
        val pts = nextCapturePts()
        val capture = ScreenCaptureInput(pts, frameId) { rgba.retain() }
        var nextPixels: ScreenCaptureBuffer? = null
        var published = false
        try {
            pending.expect(capture)
            published = true
            admission.expect(pts, frameId)
            nextPixels = rgba.retain()
            codec.queueInputBuffer(index, 0, config.width * config.height * 3 / 2, pts, 0)
        } catch (failure: Throwable) {
            val rollbackInput = !published || pending.cancel(capture)
            admission.cancel(pts)
            try { nextPixels?.close() } finally { if (rollbackInput) capture.close() }
            throw failure
        }
        val previous = lastPixels
        lastPixels = nextPixels
        previous?.close()
        return true
    }

    private fun push(data: ByteBuffer, offset: Int, length: Int, pts: Long, key: Boolean) {
        if (!this.config.hybrid) {
            when (sink.push(data, offset, length, pts, key)) {
                PUSH_OK -> Unit
                PUSH_UNKNOWN -> running = false
                else -> {
                    waitingKeyframe = true
                    val nowNs = System.nanoTime()
                    if (nowNs - lastSyncRequestNs >= SYNC_RETRY_NS) {
                        lastSyncRequestNs = nowNs
                        requestKeyFrame()
                    }
                }
            }
            return
        }
        val capture = pending.take(pts) ?: error("Videoframe ohne passende Capturereferenz")
        try {
            val total = Math.addExact(Math.addExact(20, capture.pixels.capacity), length)
            budget.buffer(ScreenCaptureBudget.TRANSPORT, total).use { packet ->
                packet.access { target ->
                    target.putInt(this.config.width); target.putInt(this.config.height); target.putLong(capture.frameId); target.putInt(length)
                    capture.pixels.access { target.put(it) }
                    val video = data.duplicate(); video.position(offset); video.limit(Math.addExact(offset, length)); target.put(video)
                    check(sink.push(target, 0, total, pts, key) >= 0) { "Capturereferenz vom Core abgelehnt" }
                }
            }
        } finally {
            capture.close()
        }
    }

    companion object {
        private const val TAG = "SmartExplorerScreen"
        const val KEYFRAME_INTERVAL_S = 10
        private const val MAX_ACCESS_UNIT = 16 * 1024 * 1024
        private const val DEQUEUE_TIMEOUT_US = 100_000L
        private const val DRAIN_JOIN_MS = 1_000L
        private const val SYNC_RETRY_NS = 200_000_000L
        private const val PUSH_OK = 0
        private const val PUSH_UNKNOWN = -1

        /** Name and hardware flag of the encoder [profile] would take, `null` without one. */
        fun best(profile: String = "high"): Pair<String, Boolean>? = ScreenEncoderSelection.best(profile)

        /** The offers this phone reports to the core (`screen.hostPrereqs`). */
        fun offers(): List<ScreenEncoderOffer> = ScreenEncoderSelection.offers()
    }
}
