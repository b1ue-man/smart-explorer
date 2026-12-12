// material3 1.4.0: several components may still be experimental (docs/refs/compose-material3.md §0).
@file:OptIn(ExperimentalMaterial3Api::class)

package app.smartexplorer.android.ui.sync

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import app.smartexplorer.android.R
import app.smartexplorer.android.api.ProjectApi
import app.smartexplorer.android.api.ProjectConflict
import app.smartexplorer.android.api.ProjectDevice
import app.smartexplorer.android.api.ProjectStatus
import app.smartexplorer.android.api.ProjectSummary
import app.smartexplorer.android.api.ShareDevice
import app.smartexplorer.android.service.BackgroundText
import app.smartexplorer.android.ui.common.ConfirmDialog
import app.smartexplorer.android.ui.common.ErrorCard
import app.smartexplorer.android.ui.common.LoadingBar
import app.smartexplorer.android.ui.common.SeIcon

/** The project list is local and cheap; an open hub's status as well (a member's is a task). */
private const val LIST_INTERVAL_MS = 15_000L
private const val HUB_STATUS_INTERVAL_MS = 15_000L

private enum class ProjectDialog { Create, Join, Start, Folders, Rules, Cache, AddMember }

/**
 * Page „Projekte“ of the Sync tab (plan C7 „Android“, M10): the projects of this device; a tap opens
 * the status with the work order (start with goal and reason, submit), open conflicts, work folders,
 * rules, read cache and devices. Back closes an open project first.
 */
@Composable
internal fun ProjectsScreen(onBack: () -> Unit) {
    val vm = viewModel { ProjectsViewModel() }
    BackHandler(enabled = vm.openId != null) { vm.close() }
    if (vm.openId == null) ProjectListPage(vm, onBack) else ProjectDetailPage(vm)
    vm.details?.let { text -> ReportDialog(text, onDismiss = { vm.details = null }) }
}

@Composable
private fun ProjectListPage(vm: ProjectsViewModel, onBack: () -> Unit) {
    var dialog by remember { mutableStateOf<ProjectDialog?>(null) }
    RepeatWhileStarted(LIST_INTERVAL_MS) { vm.reload() }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Projekte") },
                navigationIcon = { IconButton(onClick = onBack) { SeIcon(R.drawable.ic_arrow_back, contentDescription = "Zurück") } },
                actions = {
                    IconButton(onClick = vm::reload) { SeIcon(R.drawable.ic_refresh, contentDescription = "Aktualisieren") }
                    Menu(
                        listOf(
                            "Projekt anlegen" to { dialog = ProjectDialog.Create },
                            "Projekt beitreten" to { vm.loadContacts(); dialog = ProjectDialog.Join },
                            "Aufräumen" to vm::cleanup,
                        ),
                    )
                },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            LoadingBar(vm.loading || vm.busy != null)
            LazyColumn(
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                vm.busy?.let { text -> item(key = "busy") { Hint(text) } }
                vm.loadError?.let { error ->
                    item(key = "error") { ErrorCard(error, title = "Projekte nicht geladen", actionLabel = "Erneut laden", onAction = vm::reload) }
                }
                if (vm.loaded && vm.projects.isEmpty()) {
                    item(key = "empty") {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text("Noch keine Projekte", style = MaterialTheme.typography.titleMedium)
                            Hint("Ein Projekt ist ein Ordner auf mehreren Geräten; Arbeitsordner gleichen laufend ab, ein Auftrag friert sie bis zur Abgabe ein.")
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Button(onClick = { dialog = ProjectDialog.Create }) { Text("Projekt anlegen") }
                                OutlinedButton(onClick = { vm.loadContacts(); dialog = ProjectDialog.Join }) { Text("Beitreten") }
                            }
                        }
                    }
                }
                items(vm.projects, key = { it.id }) { project -> ProjectCard(project, onOpen = { vm.open(project) }) }
            }
        }
    }
    when (dialog) {
        ProjectDialog.Create -> FieldsDialog(
            title = "Projekt anlegen",
            fields = listOf(
                Field("Name"),
                Field("Ordner auf diesem Gerät", supporting = "Absoluter Pfad, z. B. /storage/emulated/0/Projekte/Demo"),
                Field("Arbeitsordner", initial = ".", multiLine = true, supporting = "Je Zeile einer, relativ zum Projektordner; „.“ = ganzer Ordner"),
            ),
            confirmLabel = "Anlegen",
            onConfirm = { values -> dialog = null; vm.create(values[0], values[1], lines(values[2])) },
            onDismiss = { dialog = null },
            valid = { values -> values[0].isNotBlank() && values[1].isNotBlank() && lines(values[2]).isNotEmpty() },
        )
        ProjectDialog.Join -> ContactDialog(
            title = "Projekt beitreten",
            contacts = vm.contacts,
            fields = listOf(
                Field("Projektordner des Hauptgeräts", supporting = "Share-Ort: share://direct/<Kontakt>/<Freigabe>/<Pfad>"),
                Field("Ordner auf diesem Gerät", supporting = "Absoluter Pfad; wird angelegt, wenn er fehlt"),
            ),
            prefill = { device -> listOf(device.location, null) },
            confirmLabel = "Beitreten",
            onConfirm = { contact, values -> dialog = null; vm.join(contact, values[0], values[1]) },
            onDismiss = { dialog = null },
        )
        else -> Unit
    }
}

@Composable
private fun ProjectCard(project: ProjectSummary, onOpen: () -> Unit) {
    Card(onClick = onOpen, modifier = Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(project.name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Hint("${roleText(project.role)} · ${project.devices} Geräte · ${phaseText(project.state, project.goal)}")
            Hint(project.folder)
            if (project.workFolders.isNotEmpty()) Hint("Arbeitsordner: ${project.workFolders.joinToString(", ")}")
        }
    }
}

@Composable
private fun ProjectDetailPage(vm: ProjectsViewModel) {
    val status = vm.status
    val name = status?.name ?: vm.projects.firstOrNull { it.id == vm.openId }?.name ?: "Projekt"
    var dialog by remember { mutableStateOf<ProjectDialog?>(null) }
    var removing by remember { mutableStateOf<ProjectDevice?>(null) }
    var leaving by remember { mutableStateOf(false) }
    RepeatWhileStarted(HUB_STATUS_INTERVAL_MS) { vm.pollStatus() }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(name, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                navigationIcon = { IconButton(onClick = vm::close) { SeIcon(R.drawable.ic_arrow_back, contentDescription = "Zurück") } },
                actions = {
                    IconButton(onClick = vm::refreshStatus) { SeIcon(R.drawable.ic_refresh, contentDescription = "Aktualisieren") }
                    val leaveLabel = if (status?.isHub == true) "Projekt auflösen" else "Projekt verlassen"
                    Menu(listOf(leaveLabel to { leaving = true }))
                },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            LoadingBar(vm.statusLoading || vm.busy != null)
            LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                vm.busy?.let { text -> item(key = "busy") { Hint(text) } }
                vm.statusError?.let { error ->
                    item(key = "error") { ErrorCard(error, title = "Status nicht geladen", actionLabel = "Erneut laden", onAction = vm::refreshStatus) }
                }
                item(key = "open") { OpenCard(onView = vm::openView, onFolder = vm::openFolder) }
                if (status != null) {
                    val actions = actionsOf(status, vm.busy != null)
                    item(key = "order") {
                        OrderCard(status, actions, onStart = { dialog = ProjectDialog.Start }, onSubmit = vm::submit)
                    }
                    items(status.openConflicts, key = { "conflict:${it.deviceId}:${it.projectPath}" }) { conflict ->
                        ProjectConflictCard(conflict, enabled = actions.resolve, onKeep = { keep -> vm.resolve(conflict, keep) })
                    }
                    if (status.hubSetups.isNotEmpty()) item(key = "hub-setups") {
                        Section("Setups des Hauptgeräts", status.hubSetups)
                    }
                    val notices = notices(status)
                    if (notices.isNotEmpty()) item(key = "notices") { Section("Hinweise", notices) }
                    item(key = "folders") {
                        Section("Arbeitsordner", status.workFolders, editLabel = "Ändern".takeIf { actions.editSettings }) { dialog = ProjectDialog.Folders }
                    }
                    item(key = "rules") {
                        val rules = status.rules.ifEmpty { listOf("Nur die eingebauten Regeln") }
                        Section("Regeln", rules, editLabel = "Ändern".takeIf { actions.editSettings }) { dialog = ProjectDialog.Rules }
                    }
                    item(key = "cache") {
                        val text = listOf("Abgerufene Dateien anderer Geräte gelten ${status.cacheMinutes} min.")
                        Section("Lesecache", text, editLabel = "Ändern".takeIf { status.isHub && vm.busy == null }) { dialog = ProjectDialog.Cache }
                    }
                    item(key = "devices") {
                        DevicesCard(
                            status,
                            canAdd = actions.addMember,
                            canRemove = actions.removeMember,
                            onAdd = { vm.loadContacts(); dialog = ProjectDialog.AddMember },
                            onRemove = { removing = it },
                        )
                    }
                }
            }
        }
    }
    ProjectDetailDialogs(vm, status, dialog, close = { dialog = null })
    removing?.let { device ->
        ConfirmDialog(
            title = "Mitglied entfernen?",
            message = "„${device.label}“ wird aus dem Projekt entfernt, mit seinen Setups. Die Dateien bleiben unverändert.",
            confirmLabel = "Entfernen",
            onConfirm = { removing = null; vm.removeMember(device.deviceId) },
            onDismiss = { removing = null },
            destructive = true,
        )
    }
    if (leaving) {
        val hub = status?.isHub == true
        ConfirmDialog(
            title = if (hub) "Projekt auflösen?" else "Projekt verlassen?",
            message = if (hub) {
                "Das Projekt wird für alle Geräte aufgelöst. Die Ordner bleiben unverändert; Freigaben entfernst du selbst."
            } else {
                "Dieses Gerät verlässt das Projekt. Der Ordner bleibt unverändert; Freigaben entfernst du selbst."
            },
            confirmLabel = if (hub) "Auflösen" else "Verlassen",
            onConfirm = { leaving = false; vm.leave() },
            onDismiss = { leaving = false },
            destructive = true,
        )
    }
}

@Composable
private fun ProjectDetailDialogs(vm: ProjectsViewModel, status: ProjectStatus?, dialog: ProjectDialog?, close: () -> Unit) {
    when (dialog) {
        ProjectDialog.Start -> FieldsDialog(
            title = "Auftrag starten",
            fields = listOf(
                Field("Ziel", supporting = "Was am Ende vorliegen soll"),
                Field("Grund", supporting = "Warum der Auftrag nötig ist"),
            ),
            confirmLabel = "Starten",
            onConfirm = { values -> close(); vm.start(values[0], values[1]) },
            onDismiss = close,
        )
        ProjectDialog.Folders -> FieldsDialog(
            title = "Arbeitsordner",
            fields = listOf(
                Field("Arbeitsordner", initial = status?.workFolders.orEmpty().joinToString("\n"), multiLine = true, supporting = "Je Zeile einer; „.“ = ganzer Ordner"),
            ),
            confirmLabel = "Speichern",
            onConfirm = { values -> close(); vm.setFolders(values[0]) },
            onDismiss = close,
            valid = { values -> lines(values[0]).isNotEmpty() },
        )
        ProjectDialog.Rules -> FieldsDialog(
            title = "Regeln",
            fields = listOf(
                Field("Regeln", initial = status?.rules.orEmpty().joinToString("\n"), multiLine = true, supporting = "gitignore-Form, je Zeile eine; „!muster“ nimmt Ausgeschlossenes wieder auf"),
            ),
            confirmLabel = "Speichern",
            onConfirm = { values -> close(); vm.setRules(values[0]) },
            onDismiss = close,
            valid = { true },
        )
        ProjectDialog.Cache -> FieldsDialog(
            title = "Lesecache",
            fields = listOf(Field("Minuten", initial = (status?.cacheMinutes ?: 0).toString(), number = true)),
            confirmLabel = "Speichern",
            onConfirm = { values -> close(); values[0].trim().toIntOrNull()?.let(vm::setCacheMinutes) },
            onDismiss = close,
            valid = { values -> values[0].trim().toIntOrNull() != null },
        )
        ProjectDialog.AddMember -> ContactDialog(
            title = "Mitglied hinzufügen",
            contacts = vm.contacts,
            fields = listOf(Field("Projektordner des Mitglieds (optional)", supporting = "Share-Ort; leer = in den Freigaben des Kontakts suchen")),
            prefill = { listOf(null) },
            confirmLabel = "Hinzufügen",
            onConfirm = { contact, values -> close(); vm.addMember(contact, values[0]) },
            onDismiss = close,
            valid = { true },
        )
        else -> Unit
    }
}

/** „Projekt öffnen“ (plan C2, C7): the merged view in the Files tab; „Ordner öffnen“ keeps the local view. */
@Composable
private fun OpenCard(onView: () -> Unit, onFolder: () -> Unit) {
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onView) { Text("Projekt öffnen") }
                OutlinedButton(onClick = onFolder) { Text("Ordner öffnen") }
            }
            Hint("„Projekt öffnen“ zeigt die Dateien aller Geräte zusammengeführt im Dateien-Tab und schreibt nur in den Ordner dieses Geräts.")
            Hint("„Ordner öffnen“ zeigt nur den Ordner dieses Geräts.")
        }
    }
}

@Composable
private fun OrderCard(status: ProjectStatus, actions: ProjectActions, onStart: () -> Unit, onSubmit: () -> Unit) {
    val state = status.state
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("${roleText(status.role)} · Hauptgerät: ${status.hub}", style = MaterialTheme.typography.labelLarge)
            val phase = if (status.submitInterrupted) "Abgabe unterbrochen" else phaseText(state.phase, state.goal)
            Text(phase, style = MaterialTheme.typography.bodyMedium)
            state.reason?.takeIf { it.isNotBlank() }?.let { Hint("Grund: $it") }
            state.sinceMs?.takeIf { it > 0 }?.let { Hint("Seit ${BackgroundText.moment(it)}") }
            if (state.waitingForHub) Hint("Die Lösung wartet auf das Ende des Auftrags am Hauptgerät.")
            if (state.phase == ProjectApi.PHASE_ACTIVE && !status.hostQuiet) {
                Hint("Eine Übertragung eines anderen Geräts in einen Arbeitsordner läuft noch.")
            }
            status.hubAnswer?.let { answer ->
                Hint(if (answer.confirmed) "Hauptgerät hat den Auftrag bestätigt." else "Antwort des Hauptgeräts ausstehend${answer.cause.takeIf { it.isNotBlank() }?.let { ": $it" }.orEmpty()}")
            }
            status.pairs.filter { it.state != "confirmed" }.forEach { pair ->
                Hint("Paar ${pair.folder} · ${pair.deviceId}: ausstehend${pair.cause?.let { " ($it)" }.orEmpty()}")
            }
            status.results.takeLast(3).forEach { result -> Hint("${if (result.ok) "✓" else "✕"} ${result.text}") }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onStart, enabled = actions.start) { Text("Auftrag starten") }
                // R4-B-02: the status no longer resumes an interrupted submit; this button does, as a task.
                OutlinedButton(onClick = onSubmit, enabled = actions.submit) {
                    Text(if (status.submitInterrupted) "Abgabe fortsetzen" else "Abgeben")
                }
            }
        }
    }
}

@Composable
private fun ProjectConflictCard(conflict: ProjectConflict, enabled: Boolean, onKeep: (String) -> Unit) {
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("Konflikt: ${conflict.projectPath}", style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.error)
            Hint("Mit ${conflict.deviceLabel.ifBlank { conflict.deviceId }} · ${conflict.detail}")
            conflict.interrupted?.let { Hint("Unterbrochene Lösung „$it“ – erneut wählen.") }
            OutlinedButton(onClick = { onKeep(ProjectApi.KEEP_THIS) }, enabled = enabled, modifier = Modifier.fillMaxWidth()) { Text("Version dieses Geräts behalten") }
            OutlinedButton(onClick = { onKeep(ProjectApi.KEEP_OTHER) }, enabled = enabled, modifier = Modifier.fillMaxWidth()) {
                Text("Version von ${conflict.deviceLabel.ifBlank { "Gegenseite" }} behalten")
            }
            OutlinedButton(onClick = { onKeep(ProjectApi.KEEP_BOTH) }, enabled = enabled, modifier = Modifier.fillMaxWidth()) { Text("Beide behalten") }
        }
    }
}

@Composable
private fun DevicesCard(status: ProjectStatus, canAdd: Boolean, canRemove: Boolean, onAdd: () -> Unit, onRemove: (ProjectDevice) -> Unit) {
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("Geräte", style = MaterialTheme.typography.labelLarge)
            if (status.devices.isEmpty()) Hint("Noch keine weiteren Geräte.")
            status.devices.forEach { device ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        val label = device.label.ifBlank { device.deviceId }
                        Text(if (device.hub) "$label (Hauptgerät)" else label, style = MaterialTheme.typography.bodyMedium)
                        val seen = device.seen
                        val facts = listOfNotNull(
                            device.connection,
                            "eingefroren".takeIf { seen?.frozen == true },
                            "ausgetreten".takeIf { seen?.left == true },
                            device.answer?.let { if (it.confirmed) "Auftrag bestätigt" else "Auftrag ausstehend" },
                        )
                        Hint(facts.joinToString(" · "))
                    }
                    if (canRemove && !device.hub) TextButton(onClick = { onRemove(device) }) { Text("Entfernen") }
                }
            }
            if (status.isHub) OutlinedButton(onClick = onAdd, enabled = canAdd) { Text("Mitglied hinzufügen") }
        }
    }
}

/** A titled card with lines and an optional edit button ([editLabel] `null` = none). */
@Composable
private fun Section(title: String, lines: List<String>, editLabel: String? = null, onEdit: () -> Unit = {}) {
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(title, style = MaterialTheme.typography.labelLarge, modifier = Modifier.weight(1f))
                if (editLabel != null) TextButton(onClick = onEdit) { Text(editLabel) }
            }
            lines.forEach { Text(it, style = MaterialTheme.typography.bodySmall) }
        }
    }
}

/** Warnings, safety stops and share findings of the status, each with its next step. */
private fun notices(status: ProjectStatus): List<String> = buildList {
    addAll(status.warnings)
    addAll(status.blocked)
    addAll(status.shares.missing)
    addAll(status.shares.warnings)
    if (status.shares.otherWriters.isNotEmpty()) add("Weitere Geräte mit Schreibrecht: ${status.shares.otherWriters.joinToString(", ")}")
    if (status.shares.otherReaders.isNotEmpty()) add("Weitere Geräte mit Lesezugriff: ${status.shares.otherReaders.joinToString(", ")}")
    // Each entry carries its own rule to include it again.
    status.ambiguous.forEach { add("Ausgeschlossen trotz mehrdeutigem Namen: $it") }
    if (status.overlapping.isNotEmpty()) add("Setups ohne Projekt in einem Arbeitsordner: ${status.overlapping.joinToString(", ")}")
    addAll(status.refused)
}

private fun phaseText(phase: String, goal: String?): String = when (phase) {
    ProjectApi.PHASE_IDLE -> "Kein Auftrag – Arbeitsordner gleichen laufend ab"
    ProjectApi.PHASE_ACTIVE -> goal?.takeIf { it.isNotBlank() }?.let { "Auftrag läuft: $it" } ?: "Auftrag läuft"
    ProjectApi.PHASE_SUBMITTING -> "Abgabe läuft"
    ProjectApi.PHASE_SUBMITTED -> "Abgegeben – das Hauptgerät gleicht ab"
    ProjectApi.PHASE_CONFLICTS -> "Konflikte offen"
    else -> phase
}

private fun roleText(role: String): String = if (role == ProjectApi.ROLE_HUB) "Hauptgerät" else "Mitglied"

private fun lines(text: String): List<String> = text.lines().map { it.trim() }.filter { it.isNotEmpty() }

@Composable
private fun Hint(text: String) {
    Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun Menu(entries: List<Pair<String, () -> Unit>>) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) { SeIcon(R.drawable.ic_more_vert, contentDescription = "Weitere Aktionen") }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            entries.forEach { (label, action) ->
                DropdownMenuItem(text = { Text(label) }, onClick = { open = false; action() })
            }
        }
    }
}

/** One text field of [FieldsDialog]. */
private class Field(
    val label: String,
    val initial: String = "",
    val multiLine: Boolean = false,
    val supporting: String? = null,
    val number: Boolean = false,
)

@Composable
private fun FieldInputs(fields: List<Field>, values: MutableList<String>) {
    fields.forEachIndexed { index, field ->
        val hint = field.supporting
        OutlinedTextField(
            value = values[index],
            onValueChange = { values[index] = it },
            label = { Text(field.label) },
            supportingText = if (hint == null) null else { { Text(hint) } },
            singleLine = !field.multiLine,
            minLines = if (field.multiLine) 3 else 1,
            keyboardOptions = if (field.number) KeyboardOptions(keyboardType = KeyboardType.Number) else KeyboardOptions.Default,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun FieldsDialog(
    title: String,
    fields: List<Field>,
    confirmLabel: String,
    onConfirm: (List<String>) -> Unit,
    onDismiss: () -> Unit,
    valid: (List<String>) -> Boolean = { values -> values.all { it.isNotBlank() } },
) {
    val values = remember { mutableStateListOf(*fields.map { it.initial }.toTypedArray()) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                FieldInputs(fields, values)
            }
        },
        confirmButton = { TextButton(onClick = { onConfirm(values.toList()) }, enabled = valid(values)) { Text(confirmLabel) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Abbrechen") } },
    )
}

/**
 * A paired Direct device and text fields; [prefill] gives field values for a chosen device (`null`
 * keeps the field). The contact ID goes to `project.join`/`project.add_member`.
 */
@Composable
private fun ContactDialog(
    title: String,
    contacts: List<ShareDevice>,
    fields: List<Field>,
    prefill: (ShareDevice) -> List<String?>,
    confirmLabel: String,
    onConfirm: (String, List<String>) -> Unit,
    onDismiss: () -> Unit,
    valid: (List<String>) -> Boolean = { values -> values.all { it.isNotBlank() } },
) {
    var chosen by remember { mutableStateOf<String?>(null) }
    val values = remember { mutableStateListOf(*fields.map { it.initial }.toTypedArray()) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (contacts.isEmpty()) Hint("Keine gekoppelten Direkt-Geräte – zuerst im Share-Tab koppeln.")
                contacts.forEach { device ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        RadioButton(
                            selected = chosen == device.contactId,
                            onClick = {
                                chosen = device.contactId
                                prefill(device).forEachIndexed { index, value -> if (value != null && value.isNotBlank()) values[index] = value }
                            },
                        )
                        Text(device.name.ifBlank { device.contactId }, style = MaterialTheme.typography.bodyMedium)
                    }
                }
                FieldInputs(fields, values)
            }
        },
        confirmButton = {
            val contact = chosen
            TextButton(onClick = { if (contact != null) onConfirm(contact, values.toList()) }, enabled = contact != null && valid(values)) {
                Text(confirmLabel)
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Abbrechen") } },
    )
}

/** Reports with notes, hints and failures; the text can be selected and copied. */
@Composable
private fun ReportDialog(text: String, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Projekt") },
        text = {
            Box(Modifier.heightIn(max = 360.dp)) {
                SelectionContainer { Text(text, modifier = Modifier.verticalScroll(rememberScrollState())) }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("Schließen") } },
    )
}
