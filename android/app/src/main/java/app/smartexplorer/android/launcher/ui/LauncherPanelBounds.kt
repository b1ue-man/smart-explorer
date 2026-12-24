package app.smartexplorer.android.launcher.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp

/** Pixel budgets after safeDrawing (including the IME) has been consumed once, locally. */
internal data class LauncherPanelBounds(
    val listHeight: Int,
    val pinTitle: Boolean,
    val pinSearch: Boolean,
    val pinFooter: Boolean,
) {
    companion object {
        fun measure(safe: Int, ime: Boolean, title: Int, search: Int, footer: Int, row: Int): LauncherPanelBounds {
            val regular = safe * 4 / 5
            val minimum = title + search + footer + row
            val limit = if (ime || regular < minimum) safe else regular
            val pinTitle = limit >= minimum
            val pinFooter = limit >= footer + row
            val afterFooter = limit - if (pinFooter) footer else 0
            val pinSearch = afterFooter >= search + row
            val available = afterFooter - if (pinTitle) title else 0
            return LauncherPanelBounds(available.coerceAtLeast(0), pinTitle, pinSearch, pinFooter)
        }
    }
}

private enum class PanelSlot { Title, Search, Footer, List }

/** The list alone takes the remaining height (weight 1, fill false). Keep even a wrapped
 * footer outside its scroll owner. At extreme heights move the chrome into the same list. */
@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
@Composable
internal fun LauncherPanel(
    title: String,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
    search: (@Composable () -> Unit)? = null,
    action: (@Composable () -> Unit)? = null,
    entries: LazyListScope.() -> Unit,
) {
    val ime = WindowInsets.ime
    val state = rememberLazyListState()
    var searchHeight by remember { mutableIntStateOf(0) }
    val searchField: @Composable () -> Unit = {
        if (search != null) {
            Surface(Modifier.fillMaxWidth().onSizeChanged { searchHeight = it.height }) { search() }
        }
    }
    val panelTitle: @Composable () -> Unit = {
        Text(
            title,
            Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 8.dp).semantics { heading() },
            style = MaterialTheme.typography.titleMedium,
        )
    }
    val footer: @Composable () -> Unit = {
        FlowRow(
            Modifier.fillMaxWidth().padding(vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
        ) {
            TextButton(onClick = onClose) { Text("Schließen") }
            action?.invoke()
        }
    }
    Box(Modifier.fillMaxSize()) {
        Box(
            Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.45f))
                .clickable(indication = null, interactionSource = null, onClick = onClose),
        )
        Box(modifier.fillMaxSize().safeDrawingPadding(), contentAlignment = Alignment.BottomCenter) {
            Surface(
                Modifier.fillMaxWidth(),
                shape = MaterialTheme.shapes.extraLarge,
                tonalElevation = 6.dp,
                shadowElevation = 8.dp,
            ) {
                SubcomposeLayout(Modifier.padding(horizontal = 16.dp)) { constraints ->
                    val width = constraints.maxWidth
                    val chrome = Constraints.fixedWidth(width)
                    val head = subcompose(PanelSlot.Title, panelTitle).single().measure(chrome)
                    val foot = subcompose(PanelSlot.Footer, footer).single().measure(chrome)
                    val budget = LauncherPanelBounds.measure(
                        constraints.maxHeight, ime.getBottom(this) > 0, head.height, searchHeight, foot.height, 48.dp.roundToPx(),
                    )
                    val list = subcompose(PanelSlot.List) {
                        // One keyed text field, never an unplaced copy holding IME focus.
                        // Unpin it only if a sticky field would cover the remaining rows.
                        LaunchedEffect(budget.pinSearch) {
                            if (search != null && !budget.pinSearch) state.scrollToItem(0)
                        }
                        LazyColumn(Modifier.fillMaxWidth(), state = state) {
                            if (search != null) {
                                if (budget.pinSearch) stickyHeader(key = PanelSlot.Search) { searchField() }
                                else item(key = PanelSlot.Search) { searchField() }
                            }
                            if (!budget.pinTitle) item(key = PanelSlot.Title) { panelTitle() }
                            entries()
                            if (!budget.pinFooter) item(key = PanelSlot.Footer) { footer() }
                        }
                    }.single().measure(chrome.copy(maxHeight = budget.listHeight))
                    val top = if (budget.pinTitle) head.height else 0
                    val bottom = top + list.height
                    layout(width, bottom + if (budget.pinFooter) foot.height else 0) {
                        if (budget.pinTitle) head.place(0, 0)
                        list.place(0, top)
                        if (budget.pinFooter) foot.place(0, bottom)
                    }
                }
            }
        }
    }
}

/** Inset-local pointer coordinates. Measure the scroll viewport against the larger side only
 * once. A short menu can still prefer the smaller space below the anchor. */
internal data class MenuBounds(
    val x: Int,
    val width: Int,
    val maxHeight: Int,
    private val anchor: Int,
    private val gap: Int,
    private val top: Int,
    private val bottom: Int,
) {
    fun y(height: Int): Int {
        val below = bottom - anchor - gap
        val above = anchor - gap - top
        val start = if (height <= below || below >= above) anchor + gap else anchor - gap - height
        return start.coerceIn(top, (bottom - height).coerceAtLeast(top))
    }

    companion object {
        fun measure(w: Int, h: Int, anchorX: Int, anchorY: Int, margin: Int, desiredWidth: Int, gap: Int, row: Int): MenuBounds {
            val left = minOf(margin, ((w - 1) / 2).coerceAtLeast(0))
            val top = minOf(margin, ((h - 1) / 2).coerceAtLeast(0))
            val width = minOf(desiredWidth, (w - 2 * margin).coerceAtLeast(1))
            val x = (anchorX.coerceIn(0, w) - width / 2).coerceIn(left, (w - left - width).coerceAtLeast(left))
            val y = anchorY.coerceIn(0, h)
            val bottom = h - top
            val space = maxOf(y - top, bottom - y) - gap
            val height = space.coerceAtLeast(row).coerceAtMost(bottom - top)
            return MenuBounds(x, width, height, y, gap, top, bottom)
        }
    }
}

/** Crossing slop before the long-press timeout gives the gesture to verticalScroll.
 * Once the host takes over, neither motion nor release can become a click again. */
internal enum class MenuPress {
    Pending, Scrolling, Dragging;

    fun moved(distance: Float, slop: Float): MenuPress =
        if (this == Pending && distance > slop) Scrolling else this

    fun held(): MenuPress = if (this == Pending) Dragging else this

    val suppressTap: Boolean get() = this != Pending
}

/** Only an actual row tap has an action. A tap on the sibling scrim just dismisses. */
internal fun menuTap(onClose: () -> Unit, rowAction: (() -> Unit)? = null) {
    rowAction?.invoke()
    onClose()
}
