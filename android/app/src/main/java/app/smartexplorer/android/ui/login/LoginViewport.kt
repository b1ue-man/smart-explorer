@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package app.smartexplorer.android.ui.login

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.ui.common.AdaptiveForm
import app.smartexplorer.android.ui.common.AdaptiveFrame
import app.smartexplorer.android.ui.common.isLowHeight

/** The outer dimensions are safe dp. The inner budget is measured *after* wrapping the footer. */
internal data class LoginViewport(val safeWidth: Int, val safeHeight: Int) {
    val sideWidth = if (safeWidth >= 640 && isLowHeight(safeHeight)) 280 else 0

    /** Maximum space above the picture in the stacked layout. */
    fun detailLimit(remaining: Int): Int {
        val cap = minOf(remaining * 2 / 5, remaining - 96)
        // Do not turn the scrollable controls into a strip narrower than one touch target.
        return if (cap >= 48) cap else 0
    }
}

@Composable
internal fun LoginLayout(
    onEnd: () -> Unit,
    onClose: () -> Unit,
    onHideImage: () -> Unit,
    details: @Composable () -> Unit,
    image: @Composable () -> Unit,
) {
    // Keep the AndroidView's identity when an IME resize moves the tools. The keyboard bridge
    // remains outside both branches, as does the session that owns the rendered token.
    val currentImage by rememberUpdatedState(image)
    val canvas = remember { movableContentOf { currentImage() } }
    val scroll = rememberScrollState()
    Surface(Modifier.fillMaxSize()) {
        BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) {
            val viewport = LoginViewport(maxWidth.value.toInt(), maxHeight.value.toInt())
            val split = viewport.sideWidth > 0
            var detailsOnly by remember(split) { mutableStateOf(false) }
            val actions: @Composable () -> Unit = {
                FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                    TextButton(onClick = onEnd) { Text("Beenden") }
                    TextButton(onClick = onClose) { Text("Schließen") }
                    if (!split) {
                        TextButton(onClick = {
                            if (!detailsOnly) onHideImage()
                            detailsOnly = !detailsOnly
                        }) { Text(if (detailsOnly) "Bild" else "Details") }
                    }
                }
            }
            if (split) {
                Row(Modifier.fillMaxSize()) {
                    Box(Modifier.weight(1f).fillMaxHeight()) { canvas() }
                    AdaptiveForm(Modifier.width(viewport.sideWidth.dp).fillMaxHeight(), footer = actions) {
                        Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) { details() }
                    }
                }
            } else {
                AdaptiveFrame(Modifier.fillMaxSize(), form = false, footer = actions) {
                    BoxWithConstraints(Modifier.fillMaxSize()) {
                        val limit = viewport.detailLimit(maxHeight.value.toInt())
                        Column(Modifier.fillMaxSize()) {
                            if (detailsOnly || limit > 0) {
                                val size = if (detailsOnly) Modifier.fillMaxSize() else Modifier.heightIn(max = limit.dp)
                                Column(size.fillMaxWidth().verticalScroll(scroll).padding(horizontal = 8.dp)) { details() }
                            }
                            if (!detailsOnly) Box(Modifier.fillMaxWidth().weight(1f)) { canvas() }
                        }
                    }
                }
            }
        }
    }
}
