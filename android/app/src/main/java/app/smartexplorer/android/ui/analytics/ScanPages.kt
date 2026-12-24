package app.smartexplorer.android.ui.analytics

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.R
import app.smartexplorer.android.core.TaskInfo
import app.smartexplorer.android.ui.common.AdaptiveFrame
import app.smartexplorer.android.ui.common.ErrorCard
import app.smartexplorer.android.ui.common.Format
import app.smartexplorer.android.ui.common.SeIcon
import app.smartexplorer.android.ui.more.SubPageScaffold
import app.smartexplorer.android.ui.more.rememberTask
import app.smartexplorer.android.ui.picker.LocationPickerDialog

/**
 * First page of analysis and duplicate search: place (target picker), tool [options], start
 * button, error of the last attempt.
 */
@Composable
internal fun ScanSetupPage(
    title: String,
    location: String?,
    onLocation: (String) -> Unit,
    error: String?,
    startLabel: String,
    onStart: () -> Unit,
    onClose: () -> Unit,
    hint: String,
    options: @Composable () -> Unit = {},
) {
    var picking by remember { mutableStateOf(false) }
    SubPageScaffold(title = title, onBack = onClose) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Ort", style = MaterialTheme.typography.labelLarge)
            OutlinedCard(onClick = { picking = true }, modifier = Modifier.fillMaxWidth()) {
                Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    SeIcon(R.drawable.ic_folder, contentDescription = null)
                    Text(
                        location ?: "Ort wählen",
                        style = MaterialTheme.typography.bodyLarge,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    SeIcon(R.drawable.ic_chevron_right, contentDescription = null)
                }
            }
            options()
            Button(onClick = onStart, enabled = location != null) { Text(startLabel) }
            error?.let { ErrorCard(it, title = "Nicht abgeschlossen") }
            Text(hint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    if (picking) {
        LocationPickerDialog(
            title = "Ort wählen",
            initialLocation = location,
            confirmLabel = "Wählen",
            onPick = {
                picking = false
                onLocation(it)
            },
            onDismiss = { picking = false },
        )
    }
}

/**
 * Running scan: place, files and bytes so far (a determinate bar once the core reports totals:
 * for a remote analysis the transfer of the finished result), the core's phase, current folder and
 * how long the other device has been silent (full lines in the scrolling report) and [Abbrechen]
 * ([cancelEnabled]: also before the task exists).
 * [preparing] describes the work before the task exists (instead of "Wird gestartet …").
 */
@Composable
internal fun ScanProgressPage(
    title: String,
    location: String?,
    taskId: String?,
    onCancel: () -> Unit,
    onClose: () -> Unit,
    cancelEnabled: Boolean = taskId != null,
    preparing: String? = null,
) {
    val task = rememberTask(taskId)
    val status = preparing?.takeIf { task == null } ?: progressLine(task)
    val messages = remember(task?.message) { scanMessages(task?.message) }
    SubPageScaffold(title = title, onBack = onClose) { padding ->
        AdaptiveFrame(
            modifier = Modifier.fillMaxSize().padding(padding).consumeWindowInsets(padding).padding(16.dp),
            form = false,
            footer = {
                val fraction = task?.let { Format.fraction(it.doneBytes, it.totalBytes) ?: Format.fraction(it.doneItems, it.totalItems) }
                val progress = Modifier.fillMaxWidth().padding(vertical = 12.dp).semantics {
                    liveRegion = LiveRegionMode.Polite
                    stateDescription = status
                }
                if (fraction != null) {
                    LinearProgressIndicator(progress = { fraction }, modifier = progress)
                } else {
                    LinearProgressIndicator(modifier = progress)
                }
                OutlinedButton(
                    onClick = onCancel,
                    enabled = cancelEnabled,
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                ) { Text("Abbrechen") }
            },
        ) {
            LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                item { Text(status, style = MaterialTheme.typography.titleMedium) }
                location?.let { item { Text(it, style = MaterialTheme.typography.bodyMedium) } }
                item {
                    Text(
                        "Der Scan läuft weiter, wenn diese Seite verlassen wird.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                items(messages) { line -> Text(line, style = MaterialTheme.typography.bodyMedium) }
            }
        }
    }
}

internal fun scanMessages(message: String?): List<String> =
    message.orEmpty().lineSequence().filter { it.isNotBlank() }.toList()

/**
 * "1.234 Dateien · 5,6 GB"; with byte totals (a remote analysis transferring its result) the bytes
 * are that transfer: "1.234 Dateien · Ergebnis 12 MB von 40 MB".
 */
internal fun progressLine(task: TaskInfo?): String = when {
    task == null || task.state == "queued" -> "Wird gestartet …"
    else -> buildString {
        append(task.doneItems)
        if (task.totalItems > 0) append(" von ").append(task.totalItems)
        append(" Dateien · ")
        if (task.totalBytes > 0) {
            append("Ergebnis ").append(Format.size(task.doneBytes)).append(" von ").append(Format.size(task.totalBytes))
        } else {
            val allocated = task.allocatedBytes
            when {
                allocated == null -> append(Format.size(task.doneBytes))
                // An older host counts no occupied bytes: unknown, not nothing.
                else -> append(sizesText(task.doneBytes, allocated, known = allocated > 0 || task.doneBytes == 0L))
            }
        }
    }
}
