// material3 1.4.0: several components may still be experimental (docs/refs/compose-material3.md §0).
@file:OptIn(ExperimentalMaterial3Api::class)

package app.smartexplorer.android.ui.sync

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.R
import app.smartexplorer.android.api.SyncJob
import app.smartexplorer.android.ui.common.ConfirmDialog
import app.smartexplorer.android.ui.common.ErrorCard
import app.smartexplorer.android.ui.common.LoadingBar
import app.smartexplorer.android.ui.common.SeIcon
import app.smartexplorer.android.ui.picker.LocationPickerDialog

private val WEEKDAYS = listOf("Mo", "Di", "Mi", "Do", "Fr", "Sa", "So")

/**
 * Full-screen job editor (spec F15). Every choice list comes from `sync.options`; checks run
 * locally, then through the desktop validation, and errors appear at their field.
 */
@Composable
internal fun JobEditorScreen(
    draft: JobDraft,
    onSave: () -> Unit,
    onClose: () -> Unit,
    partner: PartnerEditorState? = null,
) {
    var confirmDiscard by remember { mutableStateOf(false) }
    var picking by rememberSaveable { mutableStateOf<String?>(null) }
    val requestClose: () -> Unit = {
        if (draft.dirty) {
            confirmDiscard = true
        } else {
            onClose()
        }
    }
    BackHandler(onBack = requestClose)

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Text(if (partner != null) "Gegenstück bearbeiten" else if (draft.isNew) "Neuer Sync-Job" else "Job bearbeiten")
                },
                navigationIcon = {
                    IconButton(onClick = requestClose) { SeIcon(R.drawable.ic_close, contentDescription = "Schließen") }
                },
                actions = {
                    TextButton(onClick = onSave, enabled = !draft.saving) { Text("Speichern") }
                },
            )
        },
    ) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp),
        ) {
            LoadingBar(draft.saving)
            draft.generalErrors.forEach { message ->
                ErrorCard(message, Modifier.padding(vertical = 8.dp), title = "Nicht gespeichert")
            }
            CompositionLocalProvider(LocalPartnerEditor provides partner) {
                EditorFields(draft, partner, onPick = { picking = it })
            }
            Spacer(Modifier.height(24.dp))
        }
    }

    picking?.let { side ->
        val isA = side == SIDE_A
        LocationPickerDialog(
            title = if (isA) "Seite A wählen" else "Seite B wählen",
            initialLocation = (if (isA) draft.source else draft.target).ifBlank { null },
            confirmLabel = "Auswählen",
            onPick = { location ->
                if (isA) {
                    draft.source = location
                } else {
                    draft.target = location
                }
                picking = null
            },
            onDismiss = { picking = null },
        )
    }
    if (confirmDiscard) {
        ConfirmDialog(
            title = "Änderungen verwerfen?",
            message = "Der Job wurde nicht gespeichert.",
            confirmLabel = "Verwerfen",
            onConfirm = {
                confirmDiscard = false
                onClose()
            },
            onDismiss = { confirmDiscard = false },
            destructive = true,
        )
    }
}

@Composable
private fun EditorFields(draft: JobDraft, partner: PartnerEditorState?, onPick: (String) -> Unit) {
    if (partner != null) HintText("Geführt von ${partner.row.partner.coordinator}")
    FormTextField("Name", draft.name, { draft.name = it }, error = draft.errorFor("name"))
    MainFields(draft, onPick)
    TriggerFields(draft)
    PartnerSwitch(draft, "enabled", "Aktiv", draft.enabled, { draft.enabled = it },
        hint = "Inaktive Jobs laufen nicht automatisch.")
    HorizontalDivider(Modifier.padding(top = 8.dp))
    AdvancedHeader(draft.showAdvanced) { draft.showAdvanced = !draft.showAdvanced }
    if (draft.showAdvanced) AdvancedFields(draft)
}

private const val SIDE_A = "a"
private const val SIDE_B = "b"

@Composable
private fun MainFields(draft: JobDraft, onPick: (String) -> Unit) {
    val partner = LocalPartnerEditor.current
    if (partner == null) {
        val volumes = rememberVolumes()
        LocationField("Seite A", draft.source, volumes, onChoose = { onPick(SIDE_A) }, error = draft.errorFor("source"))
        LocationField("Seite B", draft.target, volumes, onChoose = { onPick(SIDE_B) }, error = draft.errorFor("target"))
        SectionTitle("Richtung")
        RadioGroup(draft.options.directions, draft.direction, { draft.direction = it })
        draft.errorFor("direction")?.let { ErrorText(it) }
    } else {
        val reason = "Nur auf ${partner.row.partner.coordinator} änderbar."
        PartnerReadOnly("Eigener Ordner (A)", draft.source, reason)
        PartnerReadOnly("Andere Seite (B)", draft.target, reason)
        val choices = draft.options.directions.map { option ->
            option.copy(label = when (option.value) {
                SyncJob.DIRECTION_A_TO_B -> "Hier → andere Seite"
                SyncJob.DIRECTION_B_TO_A -> "Andere Seite → hier"
                else -> "Hier ↔ andere Seite"
            })
        }
        PartnerChoice(draft, "direction", "Richtung", choices, draft.direction, draft.errorFor("direction")) {
            draft.direction = it
        }
    }
}

@Composable
private fun TriggerFields(draft: JobDraft) {
    SectionTitle("Auslöser")
    val partner = LocalPartnerEditor.current
    // "Bei Geräte-/USB-Anschluss" never fires on Android (as on Linux): hidden unless already set.
    val triggers = draft.options.triggers.filter { partner != null || it.value != SyncJob.TRIGGER_CONNECT || it.value == draft.trigger }
    RadioGroup(triggers, draft.trigger, { draft.trigger = it })
    draft.errorFor("trigger")?.let { ErrorText(it) }
    Column(Modifier.padding(start = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        when (draft.trigger) {
            SyncJob.TRIGGER_INTERVAL -> FormTextField(
                "Intervall (Minuten)",
                draft.intervalMin,
                { draft.intervalMin = it },
                error = draft.errorFor("intervalMin"),
                hint = if (partner == null) "Android plant zusätzlich den nächsten fälligen Job; Systemgrenzen und Bedingungen können den Start verzögern." else null,
                number = true,
            )
            SyncJob.TRIGGER_CALENDAR -> CalendarFields(draft)
            SyncJob.TRIGGER_REALTIME -> {
                FormTextField(
                    "Wartezeit nach Änderungen (Sekunden)",
                    draft.rtDebounceSecs,
                    { draft.rtDebounceSecs = it },
                    error = draft.errorFor("rtDebounceSecs"),
                    number = true,
                )
                if (partner == null) HintText(
                    "Echtzeit läuft im Dauerbetrieb oder bei geöffneter App; im Modus „Periodisch“ " +
                        "einmal je Hintergrundlauf.",
                )
            }
            SyncJob.TRIGGER_STARTUP -> HintText(
                if (partner == null) "Läuft einmal je Gerätestart beim ersten Hintergrundlauf."
                else "Der Koordinator entscheidet, wann der ausstehende Startlauf ausgeführt wird.",
            )
            SyncJob.TRIGGER_CONNECT -> if (partner == null) ErrorText(
                "„Bei Anschluss“ wird auf Android nicht unterstützt – bitte einen anderen Auslöser wählen.",
            ) else {
                val reason = "Nur auf ${partner.row.partner.coordinator} änderbar."
                PartnerReadOnly("Anschlussmuster", partner.row.partner.job?.connectMatch.orEmpty(), reason)
            }
            else -> Unit
        }
    }
}

@Composable
private fun CalendarFields(draft: JobDraft) {
    ChoiceRow("Zeitplan", draft.options.calendarKinds, draft.calendarKind, { draft.calendarKind = it })
    FormTextField(
        "Uhrzeit (HH:MM)",
        draft.calendarTime,
        { draft.calendarTime = it },
        error = draft.errorFor("calendar"),
    )
    if (JobDraft.isWeekly(draft.calendarKind)) {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            WEEKDAYS.forEachIndexed { index, label ->
                val bit = 1 shl index
                FilterChip(
                    selected = draft.weekdays and bit != 0,
                    onClick = { draft.weekdays = draft.weekdays xor bit },
                    label = { Text(label) },
                )
            }
        }
    }
    if (JobDraft.isMonthly(draft.calendarKind)) {
        FormTextField("Tag im Monat (1–31)", draft.monthday, { draft.monthday = it }, number = true)
    }
    if (LocalPartnerEditor.current == null) HintText("Ein Jobalarm weckt Android zum nächsten Termin. Ohne das Recht für genaue Alarme oder bei Systemgrenzen kann der Start später erfolgen.")
}

@Composable
private fun AdvancedHeader(expanded: Boolean, onToggle: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onToggle)
            .padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("Erweitert", style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
        SeIcon(if (expanded) R.drawable.ic_expand_less else R.drawable.ic_expand_more, contentDescription = null)
    }
}

@Composable
private fun AdvancedFields(draft: JobDraft) {
    val options = draft.options
    val twoWay = draft.direction == SyncJob.DIRECTION_BOTH
    if (twoWay) PartnerChoice(draft, "conflict", "Konfliktregel", options.conflicts, draft.conflict, draft.errorFor("conflict")) { draft.conflict = it }
    PartnerChoice(draft, "deletePolicy", "Löschregel", options.deletePolicies, draft.deletePolicy, draft.errorFor("deletePolicy")) { draft.deletePolicy = it }
    PartnerChoice(draft, "compare", "Vergleich", options.compares, draft.compare, draft.errorFor("compare")) { draft.compare = it }
    if (draft.compare == JobDraft.COMPARE_MTIME_SIZE) {
        PartnerTextField(draft, "modifyWindowSec", "Zeit-Toleranz (Sekunden)",
            draft.modifyWindowSec,
            { draft.modifyWindowSec = it },
            error = draft.errorFor("modifyWindowSec"),
            hint = "Zeitunterschiede bis zu so vielen Sekunden gelten als gleich (FAT/exFAT, Sommerzeit: 1–2).",
            number = true,
        )
    }
    PartnerChoice(draft, "versioning", "Versionen", options.versionings, draft.versioning, draft.errorFor("versioning")) { draft.versioning = it }
    PartnerTextField(draft, "retainDays", "Versionen behalten (Tage)",
        draft.retainDays,
        { draft.retainDays = it },
        error = draft.errorFor("retainDays"),
        number = true,
    )
    PartnerTextField(draft, "retainCount", "Versionen je Datei behalten (0 = unbegrenzt)", draft.retainCount,
        { draft.retainCount = it }, error = draft.errorFor("retainCount"), number = true)
    PartnerChoice(draft, "versionsLocation", "Sicherungsort", options.versionsLocations, draft.versionsLocation, draft.errorFor("versionsLocation")) { draft.versionsLocation = it }
    PartnerSwitch(draft, "includeHidden", "Versteckte Dateien einschließen", draft.includeHidden, { draft.includeHidden = it })
    PartnerSwitch(draft, "crossMounts", "Eingehängte Dateisysteme einbeziehen", draft.crossMounts, { draft.crossMounts = it },
        hint = "Links und Junctions werden weiterhin geschützt ausgelassen.")
    SectionTitle("Änderungsabdeckung")
    FormTextField("Maximale Wartezeit bei laufenden Änderungen (Sekunden)", draft.rtMaxLatencySecs,
        { draft.rtMaxLatencySecs = it }, error = draft.errorFor("rtMaxLatencySecs"), hint = "0 = automatisch.", number = true)
    FormTextField("Abstand ergänzender Abfragen (Sekunden)", draft.rtPollSecs,
        { draft.rtPollSecs = it }, error = draft.errorFor("rtPollSecs"), number = true)
    FormTextField("Kontrolllauf der Quelle(n) (Sekunden)", draft.verifyIntervalSecs,
        { draft.verifyIntervalSecs = it }, error = draft.errorFor("verifyIntervalSecs"), number = true)
    FormTextField("Vollkontrolle des reinen Ziels (Sekunden)", draft.verifyTargetSecs,
        { draft.verifyTargetSecs = it }, error = draft.errorFor("verifyTargetSecs"), number = true)
    HintText(
        if (LocalPartnerEditor.current == null)
            "0 schaltet die jeweilige Einstellung aus. Bei eingeschränkten Änderungshinweisen bleiben notwendige Sicherheitsabfragen aktiv; MediaStore erfasst nicht alle Dateien."
        else "0 schaltet die jeweilige Einstellung aus. Der Koordinator führt die Kontrollen aus.",
    )
    PartnerTextField(draft, "ignore", "Ignoriermuster",
        draft.ignore,
        { draft.ignore = it },
        error = draft.errorFor("ignore"),
        hint = "Ein Muster pro Zeile, z. B. *.tmp",
        singleLine = false,
        minLines = 3,
    )
    SectionTitle("Aktivzeit")
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FormTextField("Von (HH:MM)", draft.activeFrom, { draft.activeFrom = it }, Modifier.weight(1f))
        FormTextField("Bis (HH:MM)", draft.activeTo, { draft.activeTo = it }, Modifier.weight(1f))
    }
    val windowError = draft.errorFor("activeFromMin") ?: draft.errorFor("activeToMin")
    if (windowError != null) ErrorText(windowError) else HintText("Beide leer = immer aktiv.")
    SwitchRow("Verpasste Termine nachholen", draft.catchUp, { draft.catchUp = it })
    if (!twoWay || (LocalPartnerEditor.current != null && draft.moveFiles)) {
        PartnerSwitch(draft, "moveFiles", "Dateien verschieben",
            draft.moveFiles,
            { draft.moveFiles = it },
            hint = "Übertragene Dateien werden in der Quelle entfernt.",
        )
    }
    SectionTitle("Löschschutz")
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        PartnerTextField(draft, "maxDelete", "Höchstens (Anzahl)",
            draft.maxDelete,
            { draft.maxDelete = it },
            Modifier.weight(1f),
            error = draft.errorFor("maxDelete"),
            number = true,
        )
        PartnerTextField(draft, "maxDeletePct", "Höchstens (%)",
            draft.maxDeletePct,
            { draft.maxDeletePct = it },
            Modifier.weight(1f),
            error = draft.errorFor("maxDeletePct"),
            number = true,
        )
    }
    HintText("Bricht einen Lauf ab, der mehr löschen würde; 0 = keine Grenze.")
    PartnerTextField(draft, "maxDeleteMin", "Mindestzahl für den prozentualen Löschschutz", draft.maxDeleteMin,
        { draft.maxDeleteMin = it }, error = draft.errorFor("maxDeleteMin"), number = true)
    PartnerSwitch(draft, "useRecycleBin", "Papierkorb für lokale Löschungen",
        draft.useRecycleBin,
        { draft.useRecycleBin = it },
        hint = "Lokal gelöschte Dateien landen im Papierkorb statt endgültig gelöscht zu werden.",
    )
    TransferFields(draft)
    SectionTitle("Befehle")
    val commandHint = "Bei echten Jobläufen; läuft auf Android mit /system/bin/sh in der App-Sandbox."
    if (LocalPartnerEditor.current?.row?.partner?.hasCommands == true) {
        HintText("Befehle sind auf dem Koordinator eingerichtet; ihr Inhalt wird nicht übertragen.")
    }
    PartnerTextField(draft, "runBefore", "Befehl vorher", draft.runBefore, { draft.runBefore = it }, error = draft.errorFor("runBefore"), hint = commandHint)
    PartnerTextField(draft, "runAfter", "Befehl nachher", draft.runAfter, { draft.runAfter = it }, error = draft.errorFor("runAfter"), hint = commandHint)
    PartnerTextField(draft, "runCleanup", "Befehl bei Abbruch/Startfehler", draft.runCleanup, { draft.runCleanup = it }, error = draft.errorFor("runCleanup"), hint = commandHint)
}

/** Size and age filters, bandwidth and retries: the desktop pages "Filter" and "Übertragung". */
@Composable
private fun TransferFields(draft: JobDraft) {
    SectionTitle("Filter")
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        PartnerTextField(draft, "filterMinSizeKb", "Mindestgröße (KB)", draft.filterMinSizeKb, { draft.filterMinSizeKb = it }, Modifier.weight(1f),
            error = draft.errorFor("filterMinSizeKb"), number = true)
        PartnerTextField(draft, "filterMaxSizeKb", "Höchstgröße (KB)", draft.filterMaxSizeKb, { draft.filterMaxSizeKb = it }, Modifier.weight(1f),
            error = draft.errorFor("filterMaxSizeKb"), number = true)
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        PartnerTextField(draft, "filterMaxAgeDays", "Jünger als (Tage)", draft.filterMaxAgeDays, { draft.filterMaxAgeDays = it }, Modifier.weight(1f),
            error = draft.errorFor("filterMaxAgeDays"), number = true)
        PartnerTextField(draft, "filterMinAgeDays", "Älter als (Tage)", draft.filterMinAgeDays, { draft.filterMinAgeDays = it }, Modifier.weight(1f),
            error = draft.errorFor("filterMinAgeDays"), number = true)
    }
    HintText("Nur Dateien in diesem Bereich werden synchronisiert; 0 = keine Grenze.")
    SectionTitle("Übertragung")
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FormTextField("Bandbreite (KB/s)", draft.bwlimitKbps, { draft.bwlimitKbps = it }, Modifier.weight(1f),
            error = draft.errorFor("bwlimitKbps"), number = true)
        FormTextField("Parallel", draft.maxTransfers, { draft.maxTransfers = it }, Modifier.weight(1f),
            error = draft.errorFor("maxTransfers"), number = true)
    }
    HintText("0 = unbegrenzt bzw. automatisch.")
    PartnerSwitch(draft, "atomicCopy", "Sichere Kopien", draft.atomicCopy, { draft.atomicCopy = it },
        hint = "Erst in eine temporäre Datei schreiben, dann umbenennen.")
    PartnerSwitch(draft, "verifyCopies", "Nach dem Kopieren überprüfen", draft.verifyCopies, { draft.verifyCopies = it },
        hint = "Prüft die Größe nach jeder Übertragung.")
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FormTextField("Wiederholungen", draft.retries, { draft.retries = it }, Modifier.weight(1f),
            error = draft.errorFor("retries"), number = true)
        FormTextField("Pause (Sekunden)", draft.retryDelaySecs, { draft.retryDelaySecs = it }, Modifier.weight(1f),
            error = draft.errorFor("retryDelaySecs"), number = true)
    }
}
