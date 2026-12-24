@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package app.smartexplorer.android.ui.screen

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.smartexplorer.android.R
import app.smartexplorer.android.api.ScreenDevice
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreEvent
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.ui.common.MeasuredChoice
import kotlinx.coroutines.flow.filter

/** The update intervals of the previews in milliseconds; 1 s is the default. */
private val INTERVALS = listOf(500 to R.string.screen_grid_interval_500, 1000 to R.string.screen_grid_interval_1000, 2000 to R.string.screen_grid_interval_2000, 5000 to R.string.screen_grid_interval_5000)

/** A full view opened from a tile: the device and the preview session it takes over (`null` = a new one). */
private class FullView(val device: ScreenDevice, val session: ScreenSession?)

/**
 * The group view (SCR-M9, U28-9): a tile for every device of [roomId] (all devices with `null`) with
 * a live preview. Tapping a tile opens the full view over the grid; the previews stay connected
 * while the grid is open and end with it. The host limits the number of views itself (a tile then
 * shows the text of `session_limit`); the grid sets no limit.
 */
@Composable
fun ScreenTilesScreen(roomId: String?, onClose: () -> Unit) {
    val backend = LocalScreenBackend.current
    var devices by remember { mutableStateOf<List<ScreenDevice>?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    var intervalMs by remember { mutableIntStateOf(1000) }
    var full by remember { mutableStateOf<FullView?>(null) }

    LaunchedEffect(roomId) {
        suspend fun load() {
            try {
                devices = backend.devices(roomId)
                failure = null
            } catch (e: CoreException) {
                failure = e.message
            }
        }
        load()
        // The online state of the devices follows the Share status.
        Core.events.filter { it is CoreEvent.Share }.collect { load() }
    }

    Dialog(
        onDismissRequest = onClose,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false, dismissOnClickOutside = false),
    ) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            val list = devices
            LazyVerticalGrid(
                columns = GridCells.Adaptive(minSize = 160.dp),
                modifier = Modifier.fillMaxSize().safeDrawingPadding(),
                contentPadding = PaddingValues(12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                // Both full-width rows scroll with the tiles, even if the choices alone are
                // taller than the safe viewport. Device keys and preview ownership stay intact.
                item(span = { GridItemSpan(maxLineSpan) }) {
                    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text(stringResource(R.string.screen_grid_title), Modifier.padding(vertical = 8.dp).semantics { heading() },
                            style = MaterialTheme.typography.titleMedium)
                        TextButton(onClick = onClose, modifier = Modifier.testTag("screen_grid_close")) {
                            Text(stringResource(R.string.screen_view_close))
                        }
                    }
                }
                item(span = { GridItemSpan(maxLineSpan) }) {
                    Column {
                        Text(stringResource(R.string.screen_grid_refresh), Modifier.semantics { heading() }, style = MaterialTheme.typography.bodyMedium)
                        MeasuredChoice(
                            options = INTERVALS.map { (ms, label) -> ms to stringResource(label) },
                            selected = intervalMs,
                            onSelect = { intervalMs = it },
                        )
                    }
                }
                when {
                    failure != null -> item(span = { GridItemSpan(maxLineSpan) }) {
                        Text(failure.orEmpty(), color = MaterialTheme.colorScheme.error)
                    }
                    list != null && list.isEmpty() -> item(span = { GridItemSpan(maxLineSpan) }) {
                        Text(stringResource(R.string.screen_grid_empty))
                    }
                    list != null -> items(list, key = { "${it.relation}/${it.relationId}/${it.deviceId}" }) { device ->
                        ScreenPreviewTile(device, intervalMs, full?.session) { opened, preview -> full = FullView(opened, preview) }
                    }
                }
            }
        }
        full?.let { open ->
            val title = listOfNotNull(open.device.name, open.device.roomName).joinToString(" · ")
            ScreenViewScreen(open.device.toTarget(), title, onClose = { full = null }, adopted = open.session)
        }
    }
}
