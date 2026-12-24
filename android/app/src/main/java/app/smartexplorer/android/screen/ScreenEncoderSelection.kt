package app.smartexplorer.android.screen

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.os.Build
import android.util.Log
import android.util.Range
import android.view.Surface
import app.smartexplorer.android.api.ScreenEncoderOffer

/** Codec discovery, capability negotiation, and MediaCodec configuration for [ScreenEncoder]. */
internal object ScreenEncoderSelection {
    private const val TAG = "SmartExplorerScreen"
    private const val REPEAT_AFTER_US = 200_000L

    /** The encoders of [codec], hardware first; HEVC and AV1 only the hardware ones (`isHardwareAccelerated`, API 29). */
    private fun encoders(codec: String = ScreenEncoderCodecs.H264): List<MediaCodecInfo> {
        val mime = ScreenEncoderCodecs.mime(codec) ?: return emptyList()
        return MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos
            .filter { it.isEncoder && mime in it.supportedTypes.map(String::lowercase) && !it.isAlias }
            .filter { it.isHardwareAccelerated || !ScreenEncoderCodecs.hardwareOnly(codec) }
            .sortedByDescending { it.isHardwareAccelerated }
    }

    private fun supports(info: MediaCodecInfo, profile: String, codec: String = ScreenEncoderCodecs.H264): Boolean {
        val levels = info.getCapabilitiesForType(ScreenEncoderCodecs.mime(codec) ?: return false).profileLevels
        return when {
            codec != ScreenEncoderCodecs.H264 ->
                ScreenEncoderCodecs.profile(codec, profile)?.let { wanted -> levels.any { it.profile == wanted } } == true
            profile == "cb" -> levels.any {
                it.profile == MediaCodecInfo.CodecProfileLevel.AVCProfileConstrainedBaseline ||
                    it.profile == MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline
            }
            else -> levels.any { it.profile == MediaCodecInfo.CodecProfileLevel.AVCProfileHigh }
        }
    }

    private fun pick(profile: String): MediaCodecInfo? = encoders().firstOrNull { supports(it, profile) }

    /** Each configuration is checked against the actual profile/level and size/rate pair. */
    fun open(
        config: EncoderConfig,
        construction: ScreenCaptureConstruction<MediaCodec, Surface>,
    ): Triple<MediaCodec, MediaCodecInfo, Range<Int>> {
        ScreenFrameLimits.checkedBytes(config.width, config.height)
        require(config.fps in 1..240)
        val codecName = config.codec
        val mime = ScreenEncoderCodecs.mime(codecName) ?: throw IllegalStateException("Unbekannter Codec: $codecName")
        val wantedProfile = ScreenEncoderCodecs.profile(codecName, config.profile)
            ?: throw IllegalStateException("Profil ${config.profile} gibt es für $codecName nicht")
        // Raw RGBA beside the pictures is an H.264 pair; the core sends no hybrid for HEVC and AV1.
        check(!config.hybrid || codecName == ScreenEncoderCodecs.H264) { "Hybridbilder gibt es nur mit H.264" }
        val refusals = mutableListOf<String>()
        for (info in encoders(codecName).filter { supports(it, config.profile, codecName) }) {
            val caps = info.getCapabilitiesForType(mime)
            val video = caps.videoCapabilities ?: continue
            val color = if (config.hybrid) {
                MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible
            } else {
                MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface
            }
            if (!caps.colorFormats.contains(color)) {
                refusals += "${info.name}: Eingabefarbformat nicht unterstützt"
                continue
            }
            if (!video.areSizeAndRateSupported(config.width, config.height, config.fps.toDouble())) {
                refusals += "${info.name}: ${config.width}x${config.height}@${config.fps} nicht unterstützt"
                continue
            }
            val profile = if (
                codecName == ScreenEncoderCodecs.H264 &&
                config.profile == "cb" &&
                caps.profileLevels.none { it.profile == wantedProfile }
            ) {
                MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline
            } else {
                wantedProfile
            }
            val wantedBitrate = config.bitrate.coerceIn(video.bitrateRange.lower, video.bitrateRange.upper)
            val levels = caps.profileLevels.filter { it.profile == profile }.sortedBy { it.level }.mapNotNull { entry ->
                val limits = MediaCodecInfo.CodecCapabilities.createFromProfileLevel(mime, profile, entry.level)?.videoCapabilities
                if (limits != null && limits.areSizeAndRateSupported(config.width, config.height, config.fps.toDouble())) {
                    entry.level to limits.bitrateRange
                } else {
                    null
                }
            }
            val chosen = levels.firstOrNull { it.second.contains(wantedBitrate) } ?: levels.lastOrNull()
            if (chosen == null) {
                refusals += "${info.name}: kein belegtes Profil/Level für Größe und Rate"
                continue
            }
            val level = chosen.first
            val levelRange = chosen.second
            val lowestBitrate = maxOf(video.bitrateRange.lower, levelRange.lower)
            val highestBitrate = minOf(video.bitrateRange.upper, levelRange.upper)
            if (lowestBitrate > highestBitrate) {
                refusals += "${info.name}: Datenratenbereiche von Kodierer und Level überschneiden sich nicht"
                continue
            }
            val acceptedBitrate = Range(lowestBitrate, highestBitrate)
            val bitrate = wantedBitrate.coerceIn(lowestBitrate, highestBitrate)
            val mode = listOf(
                MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR,
                MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_VBR,
            ).firstOrNull { caps.encoderCapabilities.isBitrateModeSupported(it) }
            if (mode == null) {
                refusals += "${info.name}: weder CBR noch VBR unterstützt"
                continue
            }
            for (tier in ScreenCodecLatency.encoderHintTiers(config.hybrid)) {
                val realtime = tier != ScreenCodecLatency.EncoderHints.TODAY_PLAIN
                val modern = tier == ScreenCodecLatency.EncoderHints.MODERN
                val format = MediaFormat.createVideoFormat(mime, config.width, config.height).apply {
                    setInteger(MediaFormat.KEY_COLOR_FORMAT, color)
                    setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
                    setInteger(MediaFormat.KEY_BITRATE_MODE, mode)
                    setInteger(MediaFormat.KEY_FRAME_RATE, config.fps)
                    setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, ScreenCodecLatency.keyframeIntervalS(tier, ScreenEncoder.KEYFRAME_INTERVAL_S))
                    setInteger(MediaFormat.KEY_PROFILE, profile)
                    setInteger(MediaFormat.KEY_LEVEL, level)
                    if (config.hybrid) {
                        ScreenCodecLatency.requestEncoder(this)
                    } else {
                        setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
                        if (realtime) setFloat(MediaFormat.KEY_MAX_FPS_TO_ENCODER, config.fps.toFloat())
                    }
                    if (modern) {
                        ScreenCodecLatency.intraRefreshPeriod(
                            config.fps,
                            Build.VERSION.SDK_INT,
                            caps.isFeatureSupported(MediaCodecInfo.CodecCapabilities.FEATURE_IntraRefresh),
                        )?.let { setInteger(MediaFormat.KEY_INTRA_REFRESH_PERIOD, it) }
                        if (ScreenCodecLatency.encoderLatencyAllowed(Build.VERSION.SDK_INT)) {
                            setInteger(MediaFormat.KEY_LATENCY, 1)
                        }
                    }
                    if (realtime) {
                        setInteger(MediaFormat.KEY_PRIORITY, 0)
                        setFloat(MediaFormat.KEY_OPERATING_RATE, config.fps.toFloat())
                    }
                    setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
                    setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
                    if (!config.hybrid) setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, REPEAT_AFTER_US)
                }
                if (!config.hybrid && !realtime && !caps.isFormatSupported(format)) {
                    format.removeKey(MediaFormat.KEY_MAX_B_FRAMES)
                }
                if (!caps.isFormatSupported(format)) {
                    refusals += "${info.name}: Format abgelehnt (Hinweise=$tier)"
                    continue
                }
                try {
                    val candidate = construction.ownProducer(MediaCodec.createByCodecName(info.name))
                    candidate.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                    if (config.hybrid) ScreenCodecLatency.encoderFormat(info.name, candidate.outputFormat)
                    if (realtime) {
                        val accepted = candidate.inputFormat
                        val priorityOk = !accepted.containsKey(MediaFormat.KEY_PRIORITY) ||
                            accepted.getInteger(MediaFormat.KEY_PRIORITY) == 0
                        require(priorityOk) { "Echtzeithinweise abgelehnt (priority)" }
                        if (!accepted.containsKey(MediaFormat.KEY_PRIORITY) || !accepted.containsKey(MediaFormat.KEY_OPERATING_RATE)) {
                            Log.i(TAG, "Kodierer ${info.name}: Echtzeithinweise akzeptiert ohne inputFormat-Echo (Hinweise=$tier)")
                        }
                    }
                    Log.i(TAG, "Kodierer ${info.name} ($codecName): ${config.width}x${config.height}@${config.fps}, Profil=$profile Level=$level Modus=$mode Hinweise=$tier")
                    return Triple(candidate, info, acceptedBitrate)
                } catch (e: Throwable) {
                    try {
                        construction.discardProducer()
                    } catch (cleanup: Throwable) {
                        if (cleanup !== e) try { e.addSuppressed(cleanup) } catch (_: Throwable) { Unit }
                        throw e
                    }
                    if (e !is RuntimeException) throw e
                    refusals += "${info.name}: ${(e.message ?: e.javaClass.simpleName).take(512)} (Hinweise=$tier)"
                }
            }
        }
        throw IllegalStateException("Kein passender ${codecName.uppercase()}-Kodierer: ${refusals.joinToString("; ")}")
    }

    /** Name and hardware flag of the encoder [profile] would take, `null` without one. */
    fun best(profile: String = "high"): Pair<String, Boolean>? = pick(profile)?.let { it.name to it.isHardwareAccelerated }

    /** The offers this phone reports to the core (`screen.hostPrereqs`): H.264, then HEVC and AV1 on hardware encoders. */
    fun offers(): List<ScreenEncoderOffer> = h264Offers().take(31) + videoOffers().take(8)

    private fun videoOffers(): List<ScreenEncoderOffer> = try {
        buildList {
            for (codec in ScreenEncoderCodecs.VIDEO) {
                val mime = ScreenEncoderCodecs.mime(codec) ?: continue
                for (info in encoders(codec).filter { supports(it, "main", codec) }) {
                    val caps = info.getCapabilitiesForType(mime)
                    val video = caps.videoCapabilities ?: continue
                    if (!caps.colorFormats.contains(MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)) continue
                    add(
                        ScreenEncoderOffer(
                            ScreenEncoderCodecs.offerProfile(codec),
                            info.isHardwareAccelerated,
                            minOf(video.supportedWidths.upper, ScreenFrameLimits.MAX_SIDE),
                            minOf(video.supportedHeights.upper, ScreenFrameLimits.MAX_SIDE),
                            codec = codec,
                        ),
                    )
                }
            }
        }.distinct()
    } catch (e: RuntimeException) {
        emptyList()
    }

    private fun h264Offers(): List<ScreenEncoderOffer> = buildList {
        for (profile in listOf("high", "cb")) {
            for (info in encoders().filter { supports(it, profile) }) {
                val caps = info.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC)
                val profiles = if (profile == "high") {
                    setOf(MediaCodecInfo.CodecProfileLevel.AVCProfileHigh)
                } else {
                    setOf(
                        MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline,
                        MediaCodecInfo.CodecProfileLevel.AVCProfileConstrainedBaseline,
                    )
                }
                for (limit in ScreenFrameLimits.offers(caps, profiles)) {
                    add(
                        ScreenEncoderOffer(
                            profile,
                            info.isHardwareAccelerated,
                            limit.width,
                            limit.height,
                            limit.avc?.blocks,
                            limit.avc?.blocksPerSecond,
                        ),
                    )
                }
            }
        }
    }.distinct()
}
