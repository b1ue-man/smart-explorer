package app.smartexplorer.android.ui.screen

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.R

internal enum class ScreenAction { Reconnect, Close, ExitFullscreen }

internal fun screenActions(ended: Boolean, family: Boolean, immersive: Boolean, barVisible: Boolean) = buildList {
    if (ended) {
        if (!family) add(ScreenAction.Reconnect)
        add(ScreenAction.Close)
    }
    if (!family && immersive && barVisible) add(ScreenAction.ExitFullscreen)
}

internal data class FooterLayout(val size: IntSize, val offsets: List<IntOffset>)

/** One centered row for the session actions if they fit; fullscreen always starts a new row. */
internal fun footerLayout(maxWidth: Int, actions: List<ScreenAction>, sizes: List<IntSize>): FooterLayout {
    val pair = actions.firstOrNull() == ScreenAction.Reconnect && sizes[0].width + sizes[1].width <= maxWidth
    val width = maxOf(sizes.maxOfOrNull { it.width } ?: 0, if (pair) sizes[0].width + sizes[1].width else 0)
    var y = 0
    val offsets = sizes.mapIndexed { index, size ->
        if (pair && index < 2) {
            val rowHeight = maxOf(sizes[0].height, sizes[1].height)
            val start = (width - sizes[0].width - sizes[1].width) / 2
            if (index == 1) y = rowHeight
            IntOffset(start + if (index == 0) 0 else sizes[0].width, (rowHeight - size.height) / 2)
        } else {
            IntOffset((width - size.width) / 2, y).also { y += size.height }
        }
    }
    return FooterLayout(IntSize(width, y), offsets)
}

/** The unweighted footer is measured before the header. Only the controls, never the gap
 * over the picture, own pointer input. On a very short window use one scrolling sequence. */
@Composable
internal fun ScreenControls(
    actions: List<ScreenAction>,
    onReconnect: () -> Unit,
    onClose: () -> Unit,
    onExitFullscreen: () -> Unit,
    header: @Composable (scrollTogether: Boolean) -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) {
        val footerLimit = (maxHeight - 48.dp).coerceAtLeast(0.dp)
        var needed by remember(actions) { mutableIntStateOf(0) }
        val target = with(LocalDensity.current) { 48.dp.roundToPx() }
        val together = actions.isNotEmpty() && (maxHeight < 96.dp || needed > constraints.maxHeight - target)
        val jointScroll = rememberScrollState()
        val footerScroll = rememberScrollState()
        Column(
            if (together) Modifier.fillMaxSize().verticalScroll(jointScroll, reverseScrolling = true) else Modifier.fillMaxSize(),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(if (together) Modifier else Modifier.weight(1f), contentAlignment = Alignment.TopCenter) {
                header(together)
            }
            if (actions.isNotEmpty()) {
                val footer = if (together) Modifier else Modifier.heightIn(max = footerLimit).verticalScroll(footerScroll)
                Surface(footer) {
                    Layout(
                        modifier = Modifier.onSizeChanged { needed = it.height }.padding(horizontal = 8.dp, vertical = 4.dp),
                        content = {
                            actions.forEach { action ->
                                val click = when (action) {
                                    ScreenAction.Reconnect -> onReconnect
                                    ScreenAction.Close -> onClose
                                    ScreenAction.ExitFullscreen -> onExitFullscreen
                                }
                                TextButton(onClick = click, modifier = Modifier.heightIn(min = 48.dp)) {
                                    Text(when (action) {
                                        ScreenAction.Reconnect -> stringResource(R.string.screen_view_reconnect)
                                        ScreenAction.Close -> stringResource(R.string.screen_view_close)
                                        ScreenAction.ExitFullscreen -> "Vollbild verlassen · Zurück / Randgeste"
                                    })
                                }
                            }
                        },
                    ) { children, constraints ->
                        val buttons = children.map { it.measure(constraints.copy(minWidth = 0, minHeight = 0)) }
                        val plan = footerLayout(constraints.maxWidth, actions, buttons.map { IntSize(it.width, it.height) })
                        layout(plan.size.width, plan.size.height) {
                            buttons.forEachIndexed { index, button -> button.placeRelative(plan.offsets[index]) }
                        }
                    }
                }
            }
        }
    }
}
