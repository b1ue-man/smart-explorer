package app.smartexplorer.android.launcher.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.launcher.model.GridGeometry
import app.smartexplorer.android.launcher.model.HomeItem

/**
 * The pages (U35-21). While an item is dragged or the settings sheet is open, one more empty page, „Neue
 * Seite“, stands to the right of the last one; dropping there creates it. [scrollEnabled] is false during a drag.
 */
@Composable
fun HomePager(
    state: PagerState,
    pages: List<List<HomeItem>>,
    showNewPage: Boolean,
    metrics: HomeMetrics,
    context: ItemContext,
    exclude: String?,
    scrollEnabled: Boolean,
    modifier: Modifier = Modifier,
) {
    HorizontalPager(state = state, userScrollEnabled = scrollEnabled, modifier = modifier) { index ->
        if (index < pages.size) {
            CellGridPage(pages[index], metrics, context, exclude)
        } else if (showNewPage) {
            Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                Box(
                    Modifier.fillMaxSize().clip(RoundedCornerShape(24.dp)).background(Color.White.copy(alpha = 0.18f))
                        .semantics { contentDescription = "Neue Seite" },
                    contentAlignment = Alignment.Center,
                ) { Text("Neue Seite", color = Color.White, style = MaterialTheme.typography.titleMedium) }
            }
        }
    }
}

private const val ALL_APPS = "Alle Apps"
private val ButtonPadding = 16.dp

internal data class IndicatorLabel(val buttonWidth: Dp, val labelHeightPx: Int)

/** Use Compose's actual font resolver and scaling (including nonlinear font scaling). */
@Composable
internal fun measureIndicatorLabel(widthPx: Int): IndicatorLabel {
    val measurer = rememberTextMeasurer()
    val type = MaterialTheme.typography
    val density = LocalDensity.current
    val padding = with(density) { 2 * ButtonPadding.roundToPx() }
    val minimum = with(density) { GridGeometry.INDICATOR_DP.dp.roundToPx() }
    val counter = measurer.measure("1/1", style = type.labelSmall).size.width
    val cap = (widthPx - counter).coerceAtLeast(minimum)
    val label = measurer.measure(
        ALL_APPS, style = type.labelLarge, constraints = Constraints(maxWidth = (cap - padding).coerceAtLeast(1)),
    )
    val button = (label.size.width + padding).coerceIn(minimum, cap).coerceAtMost(widthPx)
    return IndicatorLabel(with(density) { button.toDp() }, label.size.height)
}

/** The reserved band and the interactive part have exactly the same height (U35-21). */
@Composable
fun PageIndicator(
    current: Int,
    count: Int,
    onAllApps: () -> Unit,
    modifier: Modifier = Modifier,
    buttonWidth: Dp? = null,
) {
    val scheme = MaterialTheme.colorScheme
    val dark = isSystemInDarkTheme()
    val pair = remember(scheme.surface, scheme.onSurface, dark) {
        // Check opacity before converting wide-gamut colors to 8-bit sRGB (rounding).
        fun opaque(color: Color) = if (color.alpha == 1f) color.toArgb() else 0
        IndicatorColors.resolve(opaque(scheme.surface), opaque(scheme.onSurface), dark)
    }
    val ink = Color(pair.ink)
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val focused by interactions.collectIsFocusedAsState()
    BoxWithConstraints(modifier.fillMaxSize().background(Color(pair.surface))) {
        val width = buttonWidth ?: measureIndicatorLabel(constraints.maxWidth).buttonWidth
        val remaining = (maxWidth - width).coerceAtLeast(0.dp)
        val marks = PageMarks.fit(current, count, remaining.value)
        Box(
            Modifier.align(AbsoluteAlignment.CenterLeft).width(remaining).fillMaxHeight()
                .clearAndSetSemantics { contentDescription = marks.announcement },
            contentAlignment = Alignment.Center,
        ) {
            val fraction = marks.fraction
            if (fraction != null) {
                Text(
                    fraction, Modifier.horizontalScroll(rememberScrollState()),
                    color = ink, style = MaterialTheme.typography.labelSmall,
                )
            } else if (!marks.dots.isEmpty()) {
                IndicatorDots(marks, ink)
            }
        }
        // An inside outline instead of an alpha state layer keeps the checked contrast on press/focus.
        val shape = RoundedCornerShape(24.dp)
        Box(
            Modifier.align(AbsoluteAlignment.CenterRight).width(width).fillMaxHeight()
                .clip(shape)
                .then(if (pressed || focused) Modifier.border(2.dp, ink, shape) else Modifier)
                .clickable(
                    interactionSource = interactions, indication = null,
                    onClickLabel = "Alle Apps öffnen", role = Role.Button, onClick = onAllApps,
                )
                .padding(horizontal = ButtonPadding),
            contentAlignment = Alignment.Center,
        ) { Text(ALL_APPS, color = ink, style = MaterialTheme.typography.labelLarge) }
    }
}

@Composable
private fun IndicatorDots(marks: PageMarks, ink: Color) {
    Canvas(Modifier.fillMaxSize()) {
        val active = PageMarks.ACTIVE_DP.dp.toPx()
        val ring = PageMarks.RING_DP.dp.toPx()
        val gap = PageMarks.GAP_DP.dp.toPx()
        val stroke = PageMarks.STROKE_DP.dp.toPx()
        val group = active + (marks.dots.last - marks.dots.first) * (ring + gap)
        var x = (size.width - group) / 2f
        for (page in marks.dots) {
            val diameter = if (page == marks.current) active else ring
            val point = Offset(x + diameter / 2f, center.y)
            if (page == marks.current) drawCircle(ink, diameter / 2f, point)
            else drawCircle(ink, (diameter - stroke) / 2f, point, style = Stroke(stroke))
            x += diameter + gap
        }
    }
}
