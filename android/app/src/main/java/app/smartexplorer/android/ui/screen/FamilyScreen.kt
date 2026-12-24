@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package app.smartexplorer.android.ui.screen

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.smartexplorer.android.api.FamilyListEntry
import app.smartexplorer.android.screen.ScreenIconTarget
import app.smartexplorer.android.ui.common.AdaptiveForm
import app.smartexplorer.android.ui.common.AdaptiveFrame

/** Navigation owner. The injected renderer is the existing Bitmap/Surface
 * ScreenViewScreen in family mode; it must call FamilyWindowMenu in its Dialog. */
@Composable
fun FamilyScreen(target: ScreenTarget, entry: FamilyListEntry, deviceName: String, onBack: () -> Unit,
    render: @Composable (FamilySession, () -> Unit) -> Unit) {
    val backend = LocalScreenBackend.current
    val family = remember(target, entry.identity) { FamilySession(target, entry, deviceName, backend) }
    DisposableEffect(family) { onDispose { family.disconnect() } }
    render(family) { family.disconnect(); onBack() }
}

/** Called inside the existing renderer after its image, so local menu taps
 * cannot enter the remote image input mapper. No permanent toolbar is added. */
@Composable
fun FamilyWindowMenu(family: FamilySession, onBack: () -> Unit,
    onLocalUiOpen: (Boolean) -> Unit = {}, onKeyboard: (() -> Unit)? = null) {
    val state by family.state.collectAsState()
    var expanded by remember { mutableStateOf(false) }
    var diagnostics by remember { mutableStateOf(false) }
    var sizing by remember { mutableStateOf(false) }
    val localOpen = expanded || diagnostics || sizing
    val notifyLocal by rememberUpdatedState(onLocalUiOpen)
    LaunchedEffect(localOpen) { notifyLocal(localOpen) }
    DisposableEffect(Unit) { onDispose { notifyLocal(false) } }
    var width by remember { mutableStateOf("") }; var height by remember { mutableStateOf("") }
    val snapshot = state.family?.snapshot
    val root = snapshot?.members?.firstOrNull { it.identity == snapshot.root }
    val canControl = family.target.control && state.canControl && state.blocked == null && state.holder == "viewer"
    Box(Modifier.fillMaxSize().safeDrawingPadding()) {
        Box(Modifier.align(Alignment.TopStart).padding(8.dp)) {
            TextButton(onClick = { expanded = !expanded }) {
                ScreenAppIcon(peer = state.iconPeer,
                    target = root?.icon?.appId?.let { ScreenIconTarget.app(it) }
                        ?: ScreenIconTarget.window(family.entry.window.id),
                    reference = root?.icon.takeIf { state.iconVersion == 1 },
                    fetch = { request -> state.iconFetch?.invoke(request) })
                Text("Menü", modifier = Modifier.padding(4.dp))
            }
            DropdownMenu(expanded, onDismissRequest = { expanded = false }) {
                Text(family.title, Modifier.padding(12.dp))
                Text("Verbindung: ${state.path ?: state.state}", Modifier.padding(horizontal = 12.dp))
                state.family?.notice?.let { Text(it, Modifier.padding(12.dp)) }
                state.errorDetail?.let { Text(it, Modifier.padding(12.dp)) }
                if (!family.target.control) Text("Ansicht ohne Steuerrecht; zum Steuern das Fenster neu auswählen.", Modifier.padding(12.dp))
                state.blocked?.let { Text("Steuerung gesperrt: $it", Modifier.padding(12.dp)) }
                DropdownMenuItem(text = { Text(if (state.holder == "viewer") "Steuerung abgeben" else "Steuerung anfordern") },
                    enabled = family.target.control && state.canControl,
                    onClick = { family.control(state.holder != "viewer"); expanded = false })
                DropdownMenuItem(text = { Text("Fensterfokus bestätigen") }, enabled = canControl && root?.operations?.focus == true,
                    onClick = { root?.let { family.focus(it.identity) }; expanded = false })
                onKeyboard?.let { keyboard -> DropdownMenuItem(text = { Text("Tastatur anzeigen") },
                    enabled = canControl, onClick = { expanded = false; keyboard() }) }
                DropdownMenuItem(text = { Text("Programmgröße ändern") }, enabled = canControl && root?.operations?.resize == true,
                    onClick = { width = root?.geometry?.width?.toString().orEmpty(); height = root?.geometry?.height?.toString().orEmpty(); sizing = true; expanded = false })
                DropdownMenuItem(text = { Text("Programm schließen") }, enabled = canControl && root?.operations?.close == true,
                    onClick = { family.closeProgram(); expanded = false })
                DropdownMenuItem(text = { Text("Fensterzustand aktualisieren") }, onClick = { family.refresh() })
                DropdownMenuItem(text = { Text("Diagnose") }, onClick = { diagnostics = true; expanded = false })
                DropdownMenuItem(text = { Text("Verbindung trennen") }, onClick = { family.disconnect(); onBack() })
            }
        }
    }
    if (sizing) FamilyDialog(onDismiss = { sizing = false }, form = true) {
        AdaptiveForm(Modifier.padding(16.dp), footer = {
            FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { sizing = false }) { Text("Abbrechen") }
                val w = width.toIntOrNull()
                val h = height.toIntOrNull()
                TextButton(
                    enabled = w != null && w > 0 && h != null && h > 0,
                    onClick = {
                        if (w != null && h != null) {
                            family.resize(w, h)
                            sizing = false
                        }
                    },
                ) { Text("Anfordern") }
            }
        }) {
            Text("Programmgröße in Pixeln", Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
            OutlinedTextField(width, { width = it }, Modifier.fillMaxWidth(), label = { Text("Breite") })
            OutlinedTextField(height, { height = it }, Modifier.fillMaxWidth(), label = { Text("Höhe") })
        }
    }
    if (diagnostics) FamilyDialog(onDismiss = { diagnostics = false }, form = false) {
        AdaptiveFrame(Modifier.padding(16.dp), form = false, footer = {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { diagnostics = false }) { Text("Schließen") }
            }
        }) {
            LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                item {
                    Text("Fensterdiagnose", Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
                    Text(family.title)
                    Text("${state.state} · ${state.blocked ?: "keine gemeldete Sperre"}")
                }
                snapshot?.let { report ->
                    item { Text("Revision ${report.revision} · Layout ${report.layout_revision}") }
                    items(report.members) { member ->
                        Text("${member.kind}: ${member.title} · ${member.geometry.width}×${member.geometry.height}")
                    }
                    items(report.limitations) { limit -> Text(limit) }
                }
            }
        }
    }
}

@Composable
private fun FamilyDialog(onDismiss: () -> Unit, form: Boolean, content: @Composable () -> Unit) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        val width = if (form) Modifier.widthIn(max = 560.dp) else Modifier
        Surface(
            modifier = Modifier.safeDrawingPadding().then(width).fillMaxWidth(),
            shape = MaterialTheme.shapes.extraLarge,
            tonalElevation = 6.dp,
            content = content,
        )
    }
}
