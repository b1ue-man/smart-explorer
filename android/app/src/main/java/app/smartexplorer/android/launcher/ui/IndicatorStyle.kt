package app.smartexplorer.android.launcher.ui

import kotlin.math.floor
import kotlin.math.pow

/** Opaque sRGB colors, independent of the wallpaper under the launcher window. */
internal data class IndicatorColors(val surface: Int, val ink: Int) {
    val contrast: Double
        get() {
            val bg = luminance(surface)
            val fg = luminance(ink)
            return (maxOf(bg, fg) + 0.05) / (minOf(bg, fg) + 0.05)
        }

    private fun luminance(argb: Int): Double {
        fun channel(shift: Int): Double {
            val c = ((argb ushr shift) and 255) / 255.0
            return if (c <= 0.04045) c / 12.92 else ((c + 0.055) / 1.055).pow(2.4)
        }
        return 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    companion object {
        fun resolve(surface: Int, ink: Int, dark: Boolean): IndicatorColors {
            val actual = IndicatorColors(surface, ink)
            if ((surface ushr 24) == 255 && (ink ushr 24) == 255 && actual.contrast >= 4.5) return actual
            return if (dark) IndicatorColors(0xFF004788.toInt(), 0xFFD5E3FF.toInt())
            else IndicatorColors(0xFFD5E3FF.toInt(), 0xFF001B3C.toInt())
        }
    }
}

/** Only the visible neighbours are materialised, even for a very long list of pages. */
internal data class PageMarks(val current: Int, val total: Int, val dots: IntRange) {
    val announcement: String get() = "Seite ${current + 1} von $total"
    val fraction: String? get() = if (dots.isEmpty() && total > 1) "${current + 1}/$total" else null

    companion object {
        const val ACTIVE_DP = 8f
        const val RING_DP = 6f
        const val STROKE_DP = 2f
        const val GAP_DP = 8f

        fun fit(page: Int, count: Int, widthDp: Float): PageMarks {
            val total = count.coerceAtLeast(1)
            val current = page.coerceIn(0, total - 1)
            val capacity = 1 + floor((widthDp - ACTIVE_DP) / (RING_DP + GAP_DP)).toInt()
            if (total == 1 || capacity < 3) return PageMarks(current, total, IntRange.EMPTY)
            val visible = minOf(capacity, total)
            val start = (current - visible / 2).coerceIn(0, total - visible)
            return PageMarks(current, total, start until start + visible)
        }
    }
}
