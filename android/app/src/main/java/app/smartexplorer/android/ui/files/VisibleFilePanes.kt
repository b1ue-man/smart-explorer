package app.smartexplorer.android.ui.files

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp

/** A missing tab is a hole, not permission to move the next tab into its slot. */
internal data class VisibleFilePane<T>(val index: Int, val id: Long?, val tab: T?)

/** One composition, one resolution of the IDs for both protection and drawing. */
internal data class VisibleFilePanes<T>(
    val activePane: Int,
    val panes: List<VisibleFilePane<T>>,
) {
    val activeTab: T? get() = panes.firstOrNull { it.index == activePane }?.tab

    fun anySensitive(check: (T) -> Boolean): Boolean = panes.any { it.tab?.let(check) == true }
}

internal fun <T> visibleFilePanes(
    sideBySide: Boolean,
    paneTabs: List<Long>,
    activePane: Int,
    resolve: (Long) -> T?,
): VisibleFilePanes<T> {
    val indices = if (sideBySide) 0..1 else activePane..activePane
    return VisibleFilePanes(activePane, indices.map { index ->
        val id = paneTabs.getOrNull(index)
        VisibleFilePane(index, id, id?.let(resolve))
    })
}

/** Distances from the local safe start, in dp. The gap can be a zero-width fold. */
internal data class FileFold(val before: Float, val after: Float)

internal data class FilePanePlan(
    val logicalSplit: Boolean,
    val sideBySide: Boolean,
    val permanentPlaces: Boolean,
    val startPadding: Float = 0f,
    val endPadding: Float = 0f,
    val firstWidth: Float? = null,
    val gap: Float = 1f,
) {
    val switchable: Boolean get() = logicalSplit && !sideBySide
}

internal fun filePanePlan(expanded: Boolean, width: Float, fold: FileFold? = null): FilePanePlan {
    if (fold != null && fold.before < width && fold.after > 0f) {
        val first = fold.before.coerceIn(0f, width)
        val second = (width - fold.after).coerceIn(0f, width)
        val gap = maxOf(1f, width - first - second)
        if (!expanded || first < 320f || second < 320f || width - gap < 640f) {
            return if (first >= second) {
                FilePanePlan(expanded, false, false, endPadding = width - first)
            } else {
                FilePanePlan(expanded, false, false, startPadding = width - second)
            }
        }
        // A zero-width separating fold still needs a visible divider. Take the extra space
        // from the larger pane rather than shrinking a pane that is already at its minimum.
        val left = minOf(first, width - gap - 320f)
        val places = left >= 600f && width >= 921f
        return FilePanePlan(true, true, places, firstWidth = left - if (places) 280f else 0f, gap = gap)
    }
    return FilePanePlan(expanded, expanded && width >= 641f, expanded && width >= 921f)
}

/** A horizontal separating feature divides browser and tools if both remain usable. */
internal data class FileHeightPlan(val top: Float = 0f, val bottom: Float = 0f, val toolsStart: Float? = null, val gap: Float = 0f)

internal fun fileHeightPlan(height: Float, fold: FileFold?): FileHeightPlan {
    if (fold == null || fold.before >= height || fold.after <= 0f) return FileHeightPlan()
    val top = fold.before.coerceIn(0f, height)
    val bottom = (height - fold.after).coerceIn(0f, height)
    return when {
        top >= 192f && bottom >= 112f -> FileHeightPlan(toolsStart = fold.after, gap = fold.after - top)
        top >= bottom -> FileHeightPlan(bottom = height - top)
        else -> FileHeightPlan(top = height - bottom)
    }
}

internal fun peerPaneId(paneCount: Int, paneTabs: List<Long>, tabId: Long): Long? =
    if (paneCount < 2) null else paneTabs.take(2).firstOrNull { it != tabId }

/** Every band uses the very same slots. Missing IDs keep their original space and index. */
@Composable
internal fun PaneBand(
    vm: FilesViewModel,
    visible: VisibleFilePanes<BrowserTab>,
    plan: FilePanePlan,
    fill: Boolean = false,
    content: @Composable (Int, BrowserTab) -> Unit,
) {
    val line = MaterialTheme.colorScheme.outlineVariant
    Row(Modifier.fillMaxWidth().drawWithContent {
        drawContent()
        if (plan.sideBySide) {
            val x = plan.firstWidth?.dp?.toPx()?.plus(plan.gap.dp.toPx() / 2f) ?: (size.width / 2f)
            val center = if (layoutDirection == LayoutDirection.Rtl) size.width - x else x
            drawLine(line, Offset(center, 0f), Offset(center, size.height), strokeWidth = 1.dp.toPx())
        }
    }) {
        visible.panes.forEach { slot ->
            val pane = slot.index
            if (plan.sideBySide && pane == 1) Spacer(Modifier.width(plan.gap.dp))
            val width = if (pane == 0 && plan.firstWidth != null) Modifier.width(plan.firstWidth.dp) else Modifier.weight(1f)
            val frame = if (fill && plan.sideBySide && visible.activePane == pane) {
                Modifier.border(2.dp, MaterialTheme.colorScheme.primary)
            } else Modifier
            key(pane, slot.id) {
                Box(
                    width.then(if (fill) Modifier.fillMaxHeight() else Modifier).then(frame)
                        .pointerInput(pane) {
                            awaitPointerEventScope {
                                while (true) {
                                    awaitPointerEvent(PointerEventPass.Initial)
                                    if (vm.activePane != pane) vm.activatePane(pane)
                                }
                            }
                        },
                ) {
                    slot.tab?.let { content(pane, it) }
                }
            }
        }
    }
}
