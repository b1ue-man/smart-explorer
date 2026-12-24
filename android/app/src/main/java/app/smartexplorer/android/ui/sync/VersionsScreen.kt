@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class, androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
package app.smartexplorer.android.ui.sync

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.smartexplorer.android.R
import app.smartexplorer.android.api.*
import app.smartexplorer.android.api.SyncApi.displayText
import app.smartexplorer.android.api.SyncApi.failureText
import app.smartexplorer.android.api.SyncApi.resultAs
import app.smartexplorer.android.service.BackgroundText
import app.smartexplorer.android.ui.common.AdaptiveForm
import app.smartexplorer.android.ui.common.SeIcon
import app.smartexplorer.android.ui.common.LoadingBar
import app.smartexplorer.android.ui.files.isSensitiveLocation
import app.smartexplorer.android.ui.files.secureDialogProperties
import app.smartexplorer.android.ui.vaults.SecureWindow
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** An immutable snapshot of the displayed choice. Only changing sides keeps the same opening. */
internal data class RestoreChoice(
    val jobId: String,
    val version: SyncVersion,
    val opening: Any = Any(),
    private val legacySide: String = "a",
) {
    val side = version.side ?: legacySide
    val destination = when (side) {
        "a" -> "Wiederherstellung: Quelle"
        "b" -> "Wiederherstellung: Ziel"
        else -> "Wiederherstellung: $side"
    }
}

internal class RestoreSelection(private val jobId: String) {
    var current by mutableStateOf<RestoreChoice?>(null)
        private set

    fun open(version: SyncVersion) {
        current = RestoreChoice(jobId, version)
    }

    fun choose(shown: RestoreChoice, side: String) {
        if (shown === current && shown.version.side == null && (side == "a" || side == "b")) {
            current = shown.copy(legacySide = side)
        }
    }

    fun dismiss(shown: RestoreChoice) {
        if (current === shown) current = null
    }

    /** A dismissed, superseded or already submitted choice cannot start a second restore. */
    fun confirm(shown: RestoreChoice): RestoreChoice? {
        if (current !== shown) return null
        current = null
        return shown
    }
}

@Composable
internal fun VersionsScreen(job: SyncJob, onBack: () -> Unit) {
    key(job.id) { JobVersions(job, onBack) }
}

@Composable
private fun JobVersions(job: SyncJob, onBack: () -> Unit) {
    val scope = rememberCoroutineScope()
    var rows by remember { mutableStateOf<List<SyncVersion>>(emptyList()) }
    var reload by remember { mutableIntStateOf(0) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val selection = remember(job.id) { RestoreSelection(job.id) }
    val sensitive = job.isVault || isSensitiveLocation(job.source) || isSensitiveLocation(job.target)
    if (sensitive) SecureWindow()
    LaunchedEffect(job.id, reload) {
        loading = true
        var task: String? = null
        var ended = false
        try {
            val id = withContext(NonCancellable) { SyncApi.versions(job.id) }
            task = id
            val end = SyncApi.awaitTask(id)
            ended = true
            if (end.state == "done") {
                rows = end.resultAs<SyncVersions>()?.items ?: throw IllegalStateException("Versionsantwort ist nicht lesbar")
                error = null
            } else { error = end.failureText() }
        } catch (e: Exception) {
            if (e is kotlinx.coroutines.CancellationException) throw e
            error = e.displayText()
        } finally {
            val pending = task
            if (!ended && pending != null) withContext(NonCancellable) { runCatching { SyncApi.cancelTask(pending) } }
            loading = false
        }
    }
    Scaffold(topBar = {
        TopAppBar(title = { Text("Versionen: ${job.name}") }, navigationIcon = {
            IconButton(onClick = onBack) { SeIcon(R.drawable.ic_arrow_back, "Zurück") }
        }, actions = { IconButton(onClick = { reload++ }, enabled = !loading) { SeIcon(R.drawable.ic_refresh, "Aktualisieren") } })
    }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            LoadingBar(loading)
            LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                error?.let { item { ErrorText(it) } }
                if (!loading && rows.isEmpty() && error == null) item { Text("Keine gesicherten Versionen für diesen Job.") }
                items(rows, key = { it.token }) { version ->
                    Card {
                        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(version.path, style = MaterialTheme.typography.titleSmall)
                            HintText("${BackgroundText.moment(version.preservedMs)} · ${version.size} Bytes · ${when (version.side) { "a" -> "Quelle"; "b" -> "Ziel"; else -> "Ältere Sicherung" }}")
                            OutlinedButton(onClick = { selection.open(version) }, enabled = !loading) { Text("Wiederherstellen") }
                        }
                    }
                }
            }
        }
    }
    fun restore(shown: RestoreChoice) {
        val request = selection.confirm(shown) ?: return
        loading = true
        scope.launch {
            var task: String? = null
            var ended = false
            try {
                val id = withContext(NonCancellable) {
                    SyncApi.restoreVersion(request.jobId, request.version, request.side)
                }
                task = id
                val end = SyncApi.awaitTask(id)
                ended = true
                error = if (end.state == "done") null else end.failureText()
                if (error == null) reload++
            } catch (e: Exception) {
                if (e is kotlinx.coroutines.CancellationException) throw e
                error = e.displayText()
            } finally {
                val pending = task
                if (!ended && pending != null) withContext(NonCancellable) { runCatching { SyncApi.cancelTask(pending) } }
                loading = false
            }
        }
    }
    selection.current?.let { shown ->
        key(shown.jobId, shown.version.token, shown.opening) {
            RestoreDialog(
                shown, sensitive,
                onChoose = { selection.choose(shown, it) },
                onConfirm = { restore(shown) },
                onDismiss = { selection.dismiss(shown) },
            )
        }
    }
}

@Composable
private fun RestoreDialog(
    shown: RestoreChoice,
    sensitive: Boolean,
    onChoose: (String) -> Unit,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val version = shown.version
    Dialog(
        onDismissRequest = onDismiss,
        properties = secureDialogProperties(sensitive, usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier.widthIn(max = 560.dp).fillMaxWidth(),
            shape = MaterialTheme.shapes.extraLarge,
            tonalElevation = 6.dp,
        ) {
            AdaptiveForm(footer = {
                FlowRow(
                    Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.End,
                ) {
                    TextButton(onClick = onDismiss) { Text("Abbrechen") }
                    TextButton(onClick = onConfirm) { Text("Wiederherstellen") }
                }
            }) {
                Column(Modifier.padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text("Version wiederherstellen?", Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                    Text(
                        shown.destination,
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        style = MaterialTheme.typography.titleMedium,
                    )
                    if (version.side == null) {
                        RadioGroup(
                            listOf(SyncChoice("a", "In Quelle wiederherstellen"), SyncChoice("b", "In Ziel wiederherstellen")),
                            shown.side, onChoose,
                        )
                    }
                    Text(version.path)
                    Text("${BackgroundText.moment(version.preservedMs)}\n\nDie aktuelle Datei wird vorher gesichert. Der nächste Sync überträgt die wiederhergestellte Version auf die Gegenseite.")
                }
            }
        }
    }
}
