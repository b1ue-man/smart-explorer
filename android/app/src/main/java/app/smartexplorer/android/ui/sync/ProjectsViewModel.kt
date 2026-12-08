package app.smartexplorer.android.ui.sync

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.smartexplorer.android.api.ProjectApi
import app.smartexplorer.android.api.ProjectCleanupReport
import app.smartexplorer.android.api.ProjectConflict
import app.smartexplorer.android.api.ProjectMemberReport
import app.smartexplorer.android.api.ProjectResolveReport
import app.smartexplorer.android.api.ProjectStartReport
import app.smartexplorer.android.api.ProjectStatus
import app.smartexplorer.android.api.ProjectSubmitReport
import app.smartexplorer.android.api.ProjectSummary
import app.smartexplorer.android.api.ShareApi
import app.smartexplorer.android.api.ShareDevice
import app.smartexplorer.android.api.SyncApi.displayText
import app.smartexplorer.android.api.SyncApi.failureText
import app.smartexplorer.android.api.SyncApi.resultAs
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreEvent
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.TaskInfo
import app.smartexplorer.android.ui.AppNav
import app.smartexplorer.android.ui.NavRequest
import app.smartexplorer.android.ui.common.Snackbars
import kotlinx.coroutines.launch

/**
 * What the open project allows now (plan C4/C5, engine `policy::check_start`/`check_resolve`,
 * `members::refuse_during_order`, desktop `projects_state::allowed`): settings and members only on
 * the hub, work folders, rules and new members not while an order freezes the work folders. A hub
 * in `submitting` may submit again only when no process submits any more
 * ([ProjectStatus.submitInterrupted]): the engine's submit resumes the interrupted one (R4-B-02);
 * while another process still submits, a second submit would wait for it and run every pair again,
 * so none is offered (R42-B-02).
 */
internal data class ProjectActions(
    val start: Boolean,
    val submit: Boolean,
    val resolve: Boolean,
    val editSettings: Boolean,
    val addMember: Boolean,
    val removeMember: Boolean,
)

internal fun actionsOf(status: ProjectStatus, busy: Boolean): ProjectActions {
    val phase = status.state.phase
    val frozen = phase == ProjectApi.PHASE_ACTIVE || phase == ProjectApi.PHASE_SUBMITTING
    val idleOrConflicts = phase == ProjectApi.PHASE_IDLE || phase == ProjectApi.PHASE_CONFLICTS
    // Only a hub is ever `submitting`; a member goes from `active` to `submitted`. Only the hub's
    // status view says whether a process still submits (R42-B-02).
    val resumable = phase == ProjectApi.PHASE_SUBMITTING && status.isHub && status.submitInterrupted
    return ProjectActions(
        start = !busy && idleOrConflicts,
        submit = !busy && (phase == ProjectApi.PHASE_ACTIVE || resumable),
        resolve = !busy && idleOrConflicts && status.openConflicts.isNotEmpty(),
        editSettings = !busy && status.isHub && !frozen,
        addMember = !busy && status.isHub && !frozen,
        removeMember = !busy && status.isHub,
    )
}

/** The merged view of the project [id] over every device (plan C2): `project://<ID>/`. */
internal fun projectViewLocation(id: String): String = "project://$id/"

/**
 * Rule lines as the desktop and the engine read them (`projects_state.rs`, `rules.rs`, R4-N-01):
 * only trailing blanks go, so ` #alt` stays a pattern and ` !keep` no re-include; blank lines drop.
 */
internal fun ruleLines(text: String): List<String> = text.lines().map { it.trimEnd() }.filter { it.isNotEmpty() }

/**
 * The lines after „Auftrag gestartet“: the report's notes, the hub's cause and, as in the desktop's
 * `start_text`, the engine's hint to read files again before changing them (R4-N-02).
 */
internal fun startNotes(report: ProjectStartReport?): List<String> =
    report?.notes.orEmpty() + listOfNotNull(report?.hubAnswer?.cause?.ifBlank { null }, report?.rereadHint?.ifBlank { null })

/**
 * State of the page „Projekte“ of the Sync tab (plan C7 „Android“, M10): the project list, the
 * status of one open project and its actions. The core's `projects` event reloads both; long
 * actions (start, submit, resolve) wait for their task and report its result.
 */
internal class ProjectsViewModel : ViewModel() {
    var projects by mutableStateOf<List<ProjectSummary>>(emptyList())
        private set
    var loaded by mutableStateOf(false)
        private set
    var loading by mutableStateOf(false)
        private set
    var loadError by mutableStateOf<String?>(null)
        private set

    /** ID of the project whose status is shown; `null` = the list. */
    var openId by mutableStateOf<String?>(null)
        private set
    var status by mutableStateOf<ProjectStatus?>(null)
        private set
    var statusLoading by mutableStateOf(false)
        private set
    var statusError by mutableStateOf<String?>(null)
        private set

    /** Text of the running action; further actions wait until it ends. */
    var busy by mutableStateOf<String?>(null)
        private set

    /** Text of the details dialog (reports with notes, hints and missing shares), `null` = closed. */
    var details by mutableStateOf<String?>(null)

    /** Paired Direct devices for joining and adding members (`share.status`). */
    var contacts by mutableStateOf<List<ShareDevice>>(emptyList())
        private set

    private var reloading = false
    private var reloadAgain = false

    init {
        viewModelScope.launch {
            Core.events.collect { event -> if (event is CoreEvent.Projects) reload() }
        }
    }

    /** List and open status; a reload requested meanwhile runs once more afterwards. */
    fun reload() {
        if (reloading) {
            reloadAgain = true
            return
        }
        reloading = true
        viewModelScope.launch {
            try {
                do {
                    reloadAgain = false
                    loadList()
                    openId?.let { loadStatus(it, quiet = true) }
                } while (reloadAgain)
            } finally {
                reloading = false
            }
        }
    }

    private suspend fun loadList() {
        loading = true
        try {
            projects = ProjectApi.list()
            loadError = null
            loaded = true
        } catch (e: CoreException) {
            loadError = e.displayText()
        } finally {
            loading = false
        }
    }

    private suspend fun loadStatus(id: String, quiet: Boolean = false) {
        if (!quiet) statusLoading = true
        try {
            val fresh = ProjectApi.status(id)
            if (openId == id) {
                status = fresh
                statusError = null
            }
        } catch (e: CoreException) {
            if (openId == id) statusError = e.displayText()
        } finally {
            if (!quiet) statusLoading = false
        }
    }

    fun open(project: ProjectSummary) {
        openId = project.id
        status = null
        statusError = null
        viewModelScope.launch { loadStatus(project.id) }
    }

    fun close() {
        openId = null
        status = null
        statusError = null
    }

    /** „Projekt öffnen“ (plan C2, C7): the merged view in the Files tab; it writes only into this device's folder. */
    fun openView() {
        val id = openId ?: return
        AppNav.send(NavRequest.OpenLocation(projectViewLocation(id)))
    }

    /** „Ordner öffnen“: this device's project folder in the Files tab, the plain local view. */
    fun openFolder() {
        val folder = status?.folder ?: projects.firstOrNull { it.id == openId }?.folder
        folder?.takeIf { it.isNotBlank() }?.let { AppNav.send(NavRequest.OpenLocation(it)) }
    }

    fun refreshStatus() {
        val id = openId ?: return
        viewModelScope.launch { loadStatus(id) }
    }

    /** Periodic refresh of an open hub's status (local); a member's status is a task, so on demand only. */
    suspend fun pollStatus() {
        val id = openId ?: return
        if (status?.isHub == true && busy == null) loadStatus(id, quiet = true)
    }

    fun loadContacts() {
        viewModelScope.launch {
            contacts = try {
                ShareApi.status().devices
            } catch (e: CoreException) {
                emptyList()
            }
        }
    }

    // ── Projects ────────────────────────────────────────────────────────────

    fun create(name: String, folder: String, workFolders: List<String>) = act("Projekt wird angelegt…") {
        ProjectApi.create(name.trim(), folder.trim(), workFolders)
        Snackbars.show("Projekt „${name.trim()}“ angelegt")
    }

    fun join(contactId: String, hubFolder: String, folder: String) = act("Beitritt läuft…") {
        memberReport("Projekt beigetreten", ProjectApi.join(contactId, hubFolder.trim(), folder.trim()))
    }

    fun cleanup() = act("Aufräumen…") { cleanupReport(ProjectApi.cleanup()) }

    fun leave() {
        val id = openId ?: return
        act("Projekt wird verlassen…") {
            val report = ProjectApi.leave(id)
            close()
            val done = if (report.dissolved) "Projekt aufgelöst" else "Projekt verlassen"
            if (report.hints.isEmpty()) Snackbars.show(done) else details = (listOf("$done.") + report.hints).joinToString("\n")
        }
    }

    // ── Settings and members of the open project (hub) ──────────────────────

    fun setFolders(text: String) = withOpen("Arbeitsordner werden gespeichert…") { id ->
        ProjectApi.setFolders(id, lines(text))
    }

    fun setRules(text: String) = withOpen("Regeln werden gespeichert…") { id ->
        ProjectApi.setRules(id, ruleLines(text))
    }

    fun setCacheMinutes(minutes: Int) = withOpen("Lesecache wird gespeichert…") { id ->
        ProjectApi.setCacheMinutes(id, minutes)
    }

    fun addMember(contactId: String, memberFolder: String) = withOpen("Mitglied wird aufgenommen…") { id ->
        memberReport("Mitglied aufgenommen", ProjectApi.addMember(id, contactId, memberFolder.trim().ifBlank { null }))
    }

    fun removeMember(device: String) = withOpen("Mitglied wird entfernt…") { id ->
        ProjectApi.removeMember(id, device)
        Snackbars.show("Mitglied entfernt")
    }

    // ── Work order ──────────────────────────────────────────────────────────

    fun start(goal: String, reason: String) {
        val id = openId ?: return
        runTask("Auftrag wird gestartet…", { ProjectApi.start(id, goal.trim(), reason.trim()) }) { end ->
            val report = end.resultAs<ProjectStartReport>()
            val notes = startNotes(report)
            val text = if (report?.joined == true) "Auftrag lief bereits – beigetreten" else "Auftrag gestartet"
            if (notes.isEmpty()) Snackbars.show(text) else details = (listOf("$text.") + notes).joinToString("\n")
        }
    }

    fun submit() {
        val id = openId ?: return
        runTask("Abgabe läuft…", { ProjectApi.submit(id) }) { end ->
            val report = end.resultAs<ProjectSubmitReport>()
            if (report == null) {
                Snackbars.show("Abgegeben")
                return@runTask
            }
            val lines = buildList {
                add(report.result?.text?.ifBlank { null } ?: "Abgegeben.")
                if (report.conflicts.isNotEmpty()) add("${report.conflicts.size} Konflikte offen – unten lösen.")
                report.blocked.forEach { add("Sicherheitsstopp: $it") }
                report.skipped.forEach { add("Übersprungen: $it") }
                addAll(report.notes)
            }
            if (lines.size == 1 && report.result?.ok != false) Snackbars.show(lines.first()) else details = lines.joinToString("\n")
        }
    }

    /** [keep] is one of `ProjectApi.KEEP_*`; on the hub the conflict's device picks the pair. */
    fun resolve(conflict: ProjectConflict, keep: String) {
        val id = openId ?: return
        val device = conflict.deviceId.takeIf { status?.isHub == true && it.isNotBlank() }
        runTask("Konflikt wird gelöst…", { ProjectApi.resolve(id, conflict.projectPath, keep, device) }) { end ->
            val report = end.resultAs<ProjectResolveReport>()
            when {
                report == null -> Snackbars.show("Gelöst: ${conflict.projectPath}")
                report.ok -> Snackbars.show(report.text.ifBlank { "Gelöst: ${conflict.projectPath}" })
                else -> details = report.text
            }
        }
    }

    // ── Helpers ─────────────────────────────────────────────────────────────

    /** A short action; afterwards list and status reload (the core also emits `projects`). */
    private fun act(label: String, call: suspend () -> Unit) {
        if (busy != null) return
        busy = label
        viewModelScope.launch {
            try {
                call()
            } catch (e: CoreException) {
                details = e.displayText()
            } finally {
                busy = null
                reload()
            }
        }
    }

    private fun withOpen(label: String, call: suspend (String) -> Unit) {
        val id = openId ?: return
        act(label) { call(id) }
    }

    /** A long action: starts its task, waits for its end and reports a finished one by [report]. */
    private fun runTask(label: String, start: suspend () -> String, report: (TaskInfo) -> Unit) {
        if (busy != null) return
        busy = label
        viewModelScope.launch {
            try {
                val end = ProjectApi.awaitTask(start())
                if (end.state == "done") report(end) else details = end.failureText()
            } catch (e: CoreException) {
                details = e.displayText()
            } finally {
                busy = null
                reload()
            }
        }
    }

    private fun memberReport(done: String, report: ProjectMemberReport) {
        val lines = report.shares.missing + report.shares.warnings + report.hints
        if (lines.isEmpty()) Snackbars.show(done) else details = (listOf("$done.") + lines).joinToString("\n")
    }

    private fun cleanupReport(report: ProjectCleanupReport) {
        val removed = report.removedSetups.size + report.removedMarks.size
        val text = if (removed == 0) "Nichts aufzuräumen" else "Aufgeräumt: ${report.removedSetups.size} Setups, ${report.removedMarks.size} Sperrmarken"
        if (report.notes.isEmpty()) Snackbars.show(text) else details = (listOf("$text.") + report.notes).joinToString("\n")
    }

    /** Work folders: each line trimmed (rules keep leading blanks, [ruleLines]). */
    private fun lines(text: String): List<String> = text.lines().map { it.trim() }.filter { it.isNotEmpty() }
}
