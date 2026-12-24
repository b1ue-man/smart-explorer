package app.smartexplorer.android.ui.screen

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.smartexplorer.android.R

/** The MediaCodec decoder that runs the current picture group: the group's [codec] key, the decoder's [name] and its stage. */
data class DecoderStage(val codec: String, val name: String, val hardware: Boolean)

/**
 * The info line of the full view (plan 2026-11-14 `bildkette.md` 4.10, BK7b): the codec of the stream, the decoder stage of
 * this phone (Hardware or Software, with the decoder's name) and what the host says to „Datenrate“; [rate] says whether
 * the host knows the value. [delivery] adds the statistics texts of „Übertragung“ and the measured rate
 * ([ScreenDelivery.infoParts], user 2026-11-25).
 */
@Composable
internal fun chainInfoLine(codec: String?, stage: DecoderStage?, rate: RateNote, delivery: List<String> = emptyList()): String {
    val parts = ArrayList<String>()
    if (codec != null) {
        // The tile codec is the lossless picture.
        val key = if (codec == "tiles") ViewerCodecChoice.CODEC_LOSSLESS else codec
        parts.add(stringResource(R.string.screen_view_info_codec, stringResource(codecLabelRes(key))))
        if (stage != null && stage.codec == codec) {
            parts.add(
                stringResource(
                    if (stage.hardware) R.string.screen_view_info_decoder_hardware else R.string.screen_view_info_decoder_software,
                    stage.name,
                ),
            )
        }
    }
    when (rate) {
        RateNote.Automatic -> Unit
        is RateNote.Applied -> parts.add(stringResource(R.string.screen_view_info_rate_applied, ViewerCodecChoice.mbitText(rate.bps)))
        is RateNote.Unsupported -> parts.add(stringResource(R.string.screen_view_info_rate_unsupported, ViewerCodecChoice.mbitText(rate.bps)))
        is RateNote.Sent -> parts.add(stringResource(R.string.screen_view_info_rate_sent, ViewerCodecChoice.mbitText(rate.bps)))
    }
    parts.addAll(delivery)
    return parts.joinToString(" · ")
}

internal const val NOT_REPORTED = "nicht gemeldet"

internal fun ChainTiming.timingText(): String {
    val timing = if (frameTiming == 1) "frame_timing_v1 aktiv" else NOT_REPORTED
    val rtt = rttMs?.let { "$it ms" } ?: NOT_REPORTED
    return "Bildzeitmessung: $timing\nUmlaufzeit (RTT): $rtt"
}

internal fun StationTiming.stationText(): String {
    fun micros(value: String?) = value?.let { "$it µs" } ?: NOT_REPORTED
    return "$label · p50: ${micros(p50Us)} · p95: ${micros(p95Us)}"
}
