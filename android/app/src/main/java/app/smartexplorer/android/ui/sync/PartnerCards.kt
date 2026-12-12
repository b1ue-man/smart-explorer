package app.smartexplorer.android.ui.sync

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.api.SyncPartnerAction
import app.smartexplorer.android.service.BackgroundText
import app.smartexplorer.android.ui.common.ConfirmDialog
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

@Composable
internal fun PartnerCard(row: PartnerRow, vm: SyncViewModel) {
    val partner = row.partner
    val locked = vm.partnerBusy[partner.key] == true
    val name = partner.job?.name?.ifBlank { partner.id } ?: partner.id
    val coordinator = partner.coordinator
    var confirm by remember(partner.key, partner.epoch) { mutableStateOf<PartnerConfirmation?>(null) }

    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(name, style = MaterialTheme.typography.titleMedium)
            Text("Geführt von $coordinator · ${row.direction}")
            Text("Eigener Ordner: ${partner.ownPlace}")
            Text("Andere Seite: ${partner.otherPlace}")
            val status = when {
                partner.running -> "Läuft auf $coordinator"
                !partner.enabled -> "Pausiert"
                else -> "Aktiv"
            }
            HintText("$status · ${partner.job?.schedule.orEmpty().ifBlank { "Zeitplan unbekannt" }}")
            if (partner.receivedMs > 0) HintText("Stand: ${BackgroundText.moment(partner.receivedMs)}")
            partner.hold?.let { HintText(it) }
            partner.viewError?.let { ErrorText("Einstellungen nicht lesbar: $it") }
            partner.projectLock?.let { HintText(it) }
            partner.outboxError?.let { ErrorText("Offene Befehle nicht lesbar: $it") }
            val last = partner.last
            if (last.timeMs > 0) {
                HintText("Letzter Lauf: ${BackgroundText.moment(last.timeMs)}")
                HintText("${last.toOwn} hierher · ${last.toOther} zur anderen Seite · ${last.deleted} gelöscht · ${last.conflicts} Konflikte · ${last.errors} Fehler")
            }
            last.failure?.let { ErrorText("Letzter Fehler: ${failureText(it)}") }
            if (row.pending.isNotEmpty()) {
                Text("Offene Befehle", style = MaterialTheme.typography.labelLarge)
                row.pending.forEach { HintText(it) }
            }
            if (row.results.isNotEmpty()) {
                Text("Letzte Ergebnisse", style = MaterialTheme.typography.labelLarge)
                row.results.asReversed().forEach { HintText(it) }
            }
            val block = partner.displayBlock
            if (block != null) {
                val detail = blockText(block)
                ErrorText(detail)
                TextButton(
                    enabled = !locked && partner.confirmReason == null,
                    onClick = {
                        // Bind the dialog to the exact stop the user saw, not a later refresh.
                        confirm = PartnerConfirmation("Sicherheitsstopp bestätigen?",
                            "$detail\n\nGilt einmal für genau diesen Sicherheitsstopp.",
                            "Einmal trotzdem ausführen", true) { vm.partnerCommand(row, SyncPartnerAction.Confirm) }
                    },
                ) { Text("Trotzdem ausführen") }
                partner.confirmReason?.let { HintText(it) }
            }
            SwitchRow(
                "Aktiv auf $coordinator", partner.enabled,
                { vm.partnerCommand(row, if (it) SyncPartnerAction.Enable else SyncPartnerAction.Disable) },
                enabled = !locked,
            )
            Row {
                if (partner.running) {
                    TextButton(onClick = { vm.partnerCommand(row, SyncPartnerAction.Cancel) }, enabled = !locked) {
                        Text("Abbrechen")
                    }
                } else {
                    TextButton(
                        onClick = { vm.partnerCommand(row, SyncPartnerAction.Run) },
                        enabled = !locked && partner.enabled && partner.hold == null && block == null,
                    ) { Text("Ausführen") }
                }
                TextButton(
                    onClick = { vm.openPartner(row) },
                    enabled = !locked && partner.projectLock == null && partner.job != null,
                ) { Text("Bearbeiten") }
            }
            Row {
                TextButton(
                    enabled = !locked && partner.projectLock == null,
                    onClick = {
                        confirm = PartnerConfirmation("Setup auf $coordinator löschen?",
                            "„$name“ wird auf $coordinator gelöscht. Die synchronisierten Dateien bleiben unverändert.",
                            "Löschen", true) { vm.partnerCommand(row, SyncPartnerAction.Delete) }
                    },
                ) { Text("Löschen") }
                if (partner.canForget) {
                    TextButton(enabled = !locked, onClick = {
                        confirm = PartnerConfirmation("Gegenstück hier entfernen?",
                            "$coordinator legt es bei der nächsten Verbindung wieder an, solange das Setup dort besteht.",
                            "Hier entfernen", true) { vm.forgetPartner(row) }
                    }) { Text("Hier entfernen") }
                }
            }
            HintText("Protokoll, Vergleichen und Versionen auf $coordinator. Konflikte dort lösen.")
            HintText("Dateilisten, Protokoll und Versionsspeicher liegen beim Koordinator.")
        }
    }

    confirm?.let { request ->
        ConfirmDialog(
            title = request.title,
            message = request.message,
            confirmLabel = request.verb,
            destructive = request.destructive,
            onConfirm = { confirm = null; request.action() },
            onDismiss = { confirm = null },
        )
    }
}

private data class PartnerConfirmation(
    val title: String, val message: String, val verb: String, val destructive: Boolean, val action: () -> Unit,
)

private fun blockText(block: JsonObject): String {
    fun field(key: String) = (block[key] as? JsonPrimitive)?.contentOrNull
    val side = when (field("side")) {
        "a" -> "eigener Ordner"
        "b" -> "andere Seite"
        else -> "betroffene Seite"
    }
    return when (field("type")) {
        "mass_delete" -> "Sicherheitsstopp ($side): ${field("deletions")} von ${field("total")} Dateien würden gelöscht."
        "delete_limit" -> "Sicherheitsstopp: ${field("deletions")} Löschungen (Grenze: ${field("limit")})."
        "side_empty" -> "Sicherheitsstopp ($side): Ordner leer, zuvor ${field("previous")} Einträge."
        "replica_missing" -> "Sicherheitsstopp ($side): Replikatmarke fehlt."
        else -> "Sicherheitsstopp: Bitte den Zustand am Koordinator prüfen."
    }
}

private fun failureText(kind: String): String = when (kind) {
    "config" -> "Setup ungültig"
    "unreachable" -> "Nicht erreichbar"
    "auth" -> "Anmeldung fehlgeschlagen"
    "access" -> "Zugriff fehlt"
    "hook" -> "Einrichtungsbefehl fehlgeschlagen"
    "target_full" -> "Ziel voll"
    "internal" -> "Interner Fehler"
    else -> "Synchronisierung fehlgeschlagen"
}
