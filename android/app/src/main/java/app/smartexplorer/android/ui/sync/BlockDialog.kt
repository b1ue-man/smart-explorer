package app.smartexplorer.android.ui.sync

import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import app.smartexplorer.android.api.SyncJob
import app.smartexplorer.android.ui.common.DecisionDialog
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

internal fun canConfirmBlock(kind: String?): Boolean = when (kind) {
    "mass_delete", "delete_limit", "side_empty", "replica_missing" -> true
    else -> false
}

@Composable
internal fun BlockDialog(job: SyncJob, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    val block = job.state?.blocked ?: return
    val kind = (block.kind["type"] as? JsonPrimitive)?.contentOrNull
    val canConfirm = canConfirmBlock(kind)
    // Drop scroll and press state if a fresh stop replaces the decision on screen.
    key(job.id, block) {
        DecisionDialog(
            onDismissRequest = onDismiss,
            title = "„${job.name}“ prüfen",
            text = {
                Text(block.detail)
                Text(if (canConfirm) "Diese Freigabe gilt einmal für genau den angezeigten Sicherheitsstopp."
                    else "Bitte Einstellungen und gespeicherten Zustand prüfen.")
            },
            confirmButton = {
                if (canConfirm) TextButton(onClick = onConfirm) { Text("Einmal trotzdem ausführen") }
                else TextButton(onClick = onDismiss) { Text("Schließen") }
            },
            dismissButton = { if (canConfirm) TextButton(onClick = onDismiss) { Text("Zurück") } },
        )
    }
}
