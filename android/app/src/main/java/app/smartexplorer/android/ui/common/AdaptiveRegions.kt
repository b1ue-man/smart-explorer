package app.smartexplorer.android.ui.common

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp

enum class AdaptiveWidth { Compact, Medium, Expanded }

fun adaptiveWidth(widthDp: Int): AdaptiveWidth = when {
    widthDp < 600 -> AdaptiveWidth.Compact
    widthDp < 840 -> AdaptiveWidth.Medium
    else -> AdaptiveWidth.Expanded
}

fun isLowHeight(heightDp: Int): Boolean = heightDp < 480

fun compactHeader(heightDp: Int, imeVisible: Boolean): Boolean = heightDp <= 412 || imeVisible

/** All three distances use the same unit, relative to the window edge (not to each other). */
fun remainingBottom(safeBottom: Int, imeBottom: Int, consumedBottom: Int): Int =
    (maxOf(0, safeBottom, imeBottom) - consumedBottom.coerceAtLeast(0)).coerceAtLeast(0)

/**
 * The Compose equivalent of remainingBottom: safeDrawing includes the IME and cutouts,
 * windowInsetsPadding handles consumption by outer bars and rails during measurement.
 * Apply to the list container, not to the individual rows.
 */
@Composable
fun Modifier.adaptiveListInsets(innerPadding: PaddingValues): Modifier =
    padding(innerPadding).consumeWindowInsets(innerPadding)
        .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))

internal data class FrameBudget(val bodyHeight: Int, val scrollTogether: Boolean)

internal fun frameBudget(height: Int, footer: Int, target: Int): FrameBudget {
    val rest = (height - footer).coerceAtLeast(0)
    return FrameBudget(rest, footer > 0 && rest < target)
}

/**
 * Local dialog/sheet viewport. [body] owns its scroll (e.g. LazyColumn); it is always
 * bounded, including when a very high footer must travel with the content.
 */
@Composable
fun AdaptiveFrame(
    modifier: Modifier = Modifier,
    form: Boolean = true,
    footer: @Composable () -> Unit = {},
    body: @Composable () -> Unit,
) {
    MeasuredRegions(modifier, form, footer, plainForm = false) { body() }
}

/** Short form: the caller supplies plain, non-scrolling fields and a wrapping footer. */
@Composable
fun AdaptiveForm(
    modifier: Modifier = Modifier,
    footer: @Composable () -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    val scroll = rememberScrollState()
    MeasuredRegions(modifier, form = true, footer = footer, plainForm = true) { together ->
        Column(if (together) Modifier else Modifier.verticalScroll(scroll), content = content)
    }
}

private enum class FramePart { Footer, Body }

@Composable
private fun MeasuredRegions(
    modifier: Modifier,
    form: Boolean,
    footer: @Composable () -> Unit,
    plainForm: Boolean,
    body: @Composable (Boolean) -> Unit,
) {
    BoxWithConstraints(
        modifier.fillMaxWidth().safeDrawingPadding(),
        contentAlignment = Alignment.TopCenter,
    ) {
        val available = constraints.maxHeight
        val width = if (form) Modifier.widthIn(max = 560.dp) else Modifier
        // Normally only the body has a scroll range. When a wrapped footer would leave
        // less than one touch target, let the whole form scroll instead, in this window.
        SubcomposeLayout(width.fillMaxWidth().verticalScroll(rememberScrollState())) { outer ->
            val loose = outer.copy(minHeight = 0)
            val actions = subcompose(FramePart.Footer) {
                Column(Modifier.fillMaxWidth()) { footer() }
            }.single().measure(loose)
            val target = 48.dp.roundToPx()
            val budget = frameBudget(available, actions.height, target)
            val bodyLimit = when {
                !budget.scrollTogether -> budget.bodyHeight
                plainForm -> Constraints.Infinity
                else -> maxOf(available, target)
            }
            val fields = subcompose(FramePart.Body) {
                Column(Modifier.fillMaxWidth()) {
                    val fitted = if (bodyLimit == Constraints.Infinity) Modifier else Modifier.weight(1f, fill = false)
                    Box(fitted.fillMaxWidth()) { body(budget.scrollTogether) }
                }
            }.single().measure(loose.copy(maxHeight = bodyLimit))
            layout(outer.maxWidth, fields.height + actions.height) {
                fields.placeRelative(0, 0)
                actions.placeRelative(0, fields.height)
            }
        }
    }
}
