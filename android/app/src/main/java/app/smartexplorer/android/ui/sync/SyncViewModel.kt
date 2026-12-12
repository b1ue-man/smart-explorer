package app.smartexplorer.android.ui.sync

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.smartexplorer.android.api.BgStatus
import app.smartexplorer.android.api.SyncApi
import app.smartexplorer.android.api.SyncApi.displayText
import app.smartexplorer.android.api.SyncApi.failureText
import app.smartexplorer.android.api.SyncApi.resultAs
import app.smartexplorer.android.api.SyncConflict
import app.smartexplorer.android.api.SyncJob
import app.smartexplorer.android.api.SyncOptions
import app.smartexplorer.android.api.SyncPartner
import app.smartexplorer.android.api.SyncPartnerAction
import app.smartexplorer.android.api.SyncPartnerEditRules
import app.smartexplorer.android.api.SyncPartners
import app.smartexplorer.android.api.SyncRunResult
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreEvent
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.ui.common.Snackbars
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** Sub-pages of the Sync tab. */
internal sealed interface SyncPage {
    data object Jobs : SyncPage

    data class Editor(val draft: JobDraft, val partner: PartnerEditorState? = null) : SyncPage

    data class Conflicts(val session: ConflictSession) : SyncPage

    data class Merge(val merge: MergeSession) : SyncPage

    data object Background : SyncPage

    /** Project Sync (plan C7 „Android“): projects, their status and work orders. */
    data object Projects : SyncPage
    data class Versions(val job: SyncJob) : SyncPage
    data class Log(val job: SyncJob) : SyncPage
}

/**
 * State of the Sync tab (spec F15/F16), scoped to the activity so switching tabs keeps an open
 * editor or conflict list. All core calls run in [viewModelScope].
 */
internal class SyncViewModel : ViewModel() {
    var jobs by mutableStateOf<List<SyncJob>>(emptyList())
        private set
    var partners by mutableStateOf<List<PartnerRow>>(emptyList())
        private set
    var partnerError by mutableStateOf<String?>(null)
        private set
    var partnerBrokenCount by mutableStateOf(0)
        private set
    private val partnerRefresh = Mutex()
    val partnerBusy = mutableStateMapOf<String, Boolean>()

    var loaded by mutableStateOf(false)
        private set
    var loading by mutableStateOf(false)
        private set
    var loadError by mutableStateOf<String?>(null)
        private set
    var status by mutableStateOf<BgStatus?>(null)
        private set
    var page by mutableStateOf<SyncPage>(SyncPage.Jobs)
        private set

    /** Text for the [Details] dialog, `null` when closed. */
    var details by mutableStateOf<String?>(null)
    var confirmingBlock by mutableStateOf<SyncJob?>(null)

    /** Page switch from outside that waits for "Änderungen verwerfen?" over a dirty editor. */
    var pendingLeave by mutableStateOf<(() -> Unit)?>(null)
        private set

    /**
     * Job id → task id of runs started here until `sync.jobs` reports `runningTask`; an empty
     * id while `sync.run` has not returned yet (the card already counts as running).
     */
    val startedRuns = mutableStateMapOf<String, String>()

    private var options: SyncOptions? = null

    init {
        viewModelScope.launch {
            Core.events.collect { event -> if (event is CoreEvent.Jobs) loadJobs() }
        }
    }

    /** [Aktualisieren]: jobs and background status. */
    fun refresh() {
        reloadJobs()
        viewModelScope.launch { loadStatus() }
    }

    /** Reloads `sync.jobs` (whenever the job list is shown). */
    fun reloadJobs() {
        viewModelScope.launch { loadJobs(); loadPartners() }
    }

    /** `bg.status` for the header card; failures only leave the old status. */
    suspend fun loadStatus() {
        status = try {
            SyncApi.status()
        } catch (e: CoreException) {
            status
        }
    }

    suspend fun refreshState() {
        loadStatus()
        loadJobs(showLoading = false)
        loadPartners()
    }

    private suspend fun loadPartners() = partnerRefresh.withLock {
        try {
            val reply = SyncApi.partners()
            partners = mapPartners(reply)
            partnerBrokenCount = reply.brokenCount
            partnerError = null
        } catch (e: CoreException) {
            partnerError = e.displayText()
        }
    }

    fun openPartner(row: PartnerRow) {
        val partner = row.partner
        if (partner.projectLock != null || partner.job == null) return
        viewModelScope.launch {
            try {
                val fresh = SyncApi.partnerForEdit(partner) ?: return@launch
                val job = fresh.job
                val reason = fresh.projectLock ?: fresh.viewError
                if (reason != null || job == null) {
                    Snackbars.show(reason ?: "Gegenstück nicht lesbar.")
                    return@launch
                }
                val draft = JobDraft(job, SyncApi.partnerOptions())
                val state = PartnerEditorState(row.copy(partner = fresh), draft.build().first)
                leaveThen { page = SyncPage.Editor(draft, state) }
            } catch (e: CoreException) {
                Snackbars.show("Editor nicht verfügbar: ${e.displayText()}")
            }
        }
    }

    fun partnerCommand(row: PartnerRow, action: SyncPartnerAction) =
        partnerOperation(row) {
            SyncApi.partnerCommand(row.partner, action)
            "Befehl für ${row.partner.coordinator} vorgemerkt."
        }

    fun forgetPartner(row: PartnerRow) = partnerOperation(row) { SyncApi.partnerForget(row.partner) }

    private fun partnerOperation(row: PartnerRow, operation: suspend () -> String) {
        val key = row.partner.key
        if (partnerBusy[key] == true) return
        partnerBusy[key] = true
        viewModelScope.launch {
            try {
                Snackbars.show(operation())
            } catch (e: CoreException) {
                Snackbars.show(e.displayText())
            } finally {
                partnerBusy.remove(key)
            }
            loadPartners()
        }
    }

    private suspend fun loadJobs(showLoading: Boolean = true) {
        if (showLoading) loading = true
        try {
            jobs = SyncApi.jobs()
            loadError = null
            loaded = true
        } catch (e: CoreException) {
            loadError = e.displayText()
        } finally {
            if (showLoading) loading = false
        }
    }

    fun back() {
        when (val current = page) {
            is SyncPage.Merge -> page = SyncPage.Conflicts(current.merge.conflicts)
            is SyncPage.Conflicts -> closeConflicts(current.session)
            else -> page = SyncPage.Jobs
        }
    }

    fun showBackground() {
        page = SyncPage.Background
    }

    fun showProjects() {
        page = SyncPage.Projects
    }

    /**
     * Page switch not started on the current page (notification, mirror prefill, run snackbar):
     * an open conflict list stores its resolutions first, a dirty editor asks before discarding.
     */
    private fun leaveThen(action: () -> Unit) {
        when (val current = page) {
            is SyncPage.Conflicts -> current.session.finish(action)
            is SyncPage.Merge -> current.merge.conflicts.finish(action)
            is SyncPage.Editor -> if (current.draft.dirty) {
                pendingLeave = action
            } else {
                action()
            }
            else -> action()
        }
    }

    /** "Änderungen verwerfen?" confirmed: runs the waiting page switch. */
    fun confirmLeave() {
        val action = pendingLeave ?: return
        pendingLeave = null
        action()
    }

    fun cancelLeave() {
        pendingLeave = null
    }

    // ── Jobs ────────────────────────────────────────────────────────────────

    fun runNow(job: SyncJob) {
        job.partnerHold?.let { reason -> Snackbars.show(reason); return }
        if (job.id in startedRuns) return
        // Marked before the call returns, so a quick second tap cannot start a second run.
        startedRuns[job.id] = ""
        viewModelScope.launch {
            val taskId = try {
                SyncApi.run(job.id)
            } catch (e: CoreException) {
                startedRuns.remove(job.id)
                loadJobs()
                Snackbars.show(if (e.kind == "busy") "„${job.name}“ läuft bereits." else "„${job.name}“ nicht gestartet: ${e.displayText()}")
                return@launch
            }
            startedRuns[job.id] = taskId
            val end = try {
                SyncApi.awaitTask(taskId)
            } catch (e: CoreException) {
                startedRuns.remove(job.id)
                return@launch
            }
            startedRuns.remove(job.id)
            loadJobs()
            reportRun(job, end.state, end.resultAs<SyncRunResult>(), end.failureText())
        }
    }

    fun check(job: SyncJob) {
        if (job.id in startedRuns) return
        startedRuns[job.id] = ""
        viewModelScope.launch {
            try {
                val id = SyncApi.checkConflicts(job.id)
                startedRuns[job.id] = id
                val end = SyncApi.awaitTask(id)
                loadJobs()
                val current = jobs.firstOrNull { it.id == job.id }
                when {
                    end.state != "done" -> details = end.failureText()
                    current?.state?.blocked != null -> confirmingBlock = current
                    else -> Snackbars.show("„${job.name}“ geprüft; kein Sicherheitsstopp.")
                }
            } catch (e: CoreException) {
                details = e.displayText()
            } finally { startedRuns.remove(job.id) }
        }
    }

    fun confirmBlock() {
        val job = confirmingBlock ?: return
        val block = job.state?.blocked ?: return
        confirmingBlock = null
        viewModelScope.launch {
            try {
                SyncApi.confirmBlock(job.id, block)
                runNow(job)
            } catch (e: CoreException) {
                details = e.displayText()
                loadJobs()
            }
        }
    }

    fun openVersions(job: SyncJob) { leaveThen { page = SyncPage.Versions(job) } }

    fun openLog(job: SyncJob) { leaveThen { page = SyncPage.Log(job) } }

    private fun reportRun(job: SyncJob, state: String, result: SyncRunResult?, failure: String) {
        val name = job.name.ifBlank { "Sync-Job" }
        when {
            state == "done" && result?.blocked == true ->
                Snackbars.show("$name: angehalten", "Prüfen") { check(job) }
            state == "done" && result != null && result.conflicts > 0 ->
                Snackbars.show("$name: ${result.conflicts} Konflikte", "Konflikte") { openConflicts(job) }
            state == "done" -> Snackbars.show("$name: ${result?.summary?.ifBlank { null } ?: "fertig"}")
            state == "canceled" -> Snackbars.show("$name: abgebrochen", "Details") { details = failure }
            else -> Snackbars.show("$name fehlgeschlagen", "Details") { details = failure }
        }
    }

    fun setEnabled(job: SyncJob, enabled: Boolean) {
        viewModelScope.launch {
            try {
                val updated = SyncApi.setEnabled(job.id, enabled)
                jobs = jobs.map { if (it.id == updated.id) updated else it }
            } catch (e: CoreException) {
                Snackbars.show("Nicht geändert: ${e.displayText()}")
            }
        }
    }

    fun delete(job: SyncJob) {
        viewModelScope.launch {
            try {
                SyncApi.delete(job.id)
                jobs = jobs.filterNot { it.id == job.id }
                Snackbars.show("„${job.name}“ gelöscht")
            } catch (e: CoreException) {
                Snackbars.show("Nicht gelöscht: ${e.displayText()}")
            }
        }
    }

    // ── Editor ──────────────────────────────────────────────────────────────

    /** Opens the editor for [job], or for a new job (optionally prefilled from a mirror run). */
    fun openEditor(job: SyncJob? = null, prefill: JobPrefill? = null) {
        viewModelScope.launch {
            val opts = loadOptions() ?: return@launch
            val start = when {
                job != null -> job
                prefill != null -> prefilled(opts, prefill)
                else -> opts.defaults.copy(id = "")
            }
            leaveThen { page = SyncPage.Editor(JobDraft(start, opts)) }
        }
    }

    /** Mirror → job: one-way A→B that never deletes in the target, like the mirror run. */
    private fun prefilled(opts: SyncOptions, prefill: JobPrefill): SyncJob {
        val base = opts.defaults.copy(id = "", source = prefill.source, target = prefill.target)
        val oneWay = opts.directions.any { it.value == SyncJob.DIRECTION_A_TO_B }
        val noDelete = opts.deletePolicies.any { it.value == SyncJob.DELETE_NONE }
        return base.copy(
            direction = if (oneWay) SyncJob.DIRECTION_A_TO_B else base.direction,
            deletePolicy = if (noDelete) SyncJob.DELETE_NONE else base.deletePolicy,
        )
    }

    private suspend fun loadOptions(): SyncOptions? {
        options?.let { return it }
        return try {
            SyncApi.options().also { options = it }
        } catch (e: CoreException) {
            Snackbars.show("Editor nicht verfügbar: ${e.displayText()}")
            null
        }
    }

    /** Local checks, then the desktop validation (`sync.validate`), then `sync.save`. */
    fun save(draft: JobDraft) {
        if (draft.saving) return
        val partner = (page as? SyncPage.Editor)?.takeIf { it.draft === draft }?.partner
        if (partner != null) {
            savePartner(draft, partner)
            return
        }
        val (job, problems) = draft.build()
        draft.errors = problems
        draft.revealErrors()
        if (problems.isNotEmpty()) return
        draft.saving = true
        viewModelScope.launch {
            try {
                val errors = SyncApi.validate(job)
                if (errors.isNotEmpty()) {
                    draft.errors = errors
                    draft.revealErrors()
                    return@launch
                }
                val saved = SyncApi.save(job)
                jobs = if (jobs.any { it.id == saved.id }) jobs.map { if (it.id == saved.id) saved else it } else jobs + saved
                if ((page as? SyncPage.Editor)?.draft === draft) page = SyncPage.Jobs
                Snackbars.show("„${saved.name}“ gespeichert")
            } catch (e: CoreException) {
                draft.errors = mapOf("save" to "Nicht gespeichert: ${e.displayText()}")
            } finally {
                draft.saving = false
            }
        }
    }

    private fun savePartner(draft: JobDraft, state: PartnerEditorState) {
        if (!draft.dirty) {
            page = SyncPage.Jobs
            return
        }
        val (job, problems) = draft.build()
        draft.errors = problems
        draft.revealErrors()
        if (problems.isNotEmpty()) return
        draft.saving = true
        viewModelScope.launch {
            try {
                val partner = state.row.partner
                val result = SyncApi.previewPartnerEdit(partner, state.baseline, job)
                if (result.errors.isNotEmpty()) {
                    draft.errors = result.errors
                    return@launch
                }
                if (result.changes.isNotEmpty()) {
                    SyncApi.partnerCommand(partner, SyncPartnerAction.Edit, result.changes)
                    Snackbars.show("Änderung für ${partner.coordinator} vorgemerkt.")
                }
                if ((page as? SyncPage.Editor)?.draft === draft) page = SyncPage.Jobs
                loadPartners()
            } catch (e: CoreException) {
                draft.errors = mapOf("save" to e.displayText())
            } finally {
                draft.saving = false
            }
        }
    }

    // ── Conflicts ───────────────────────────────────────────────────────────

    fun openConflicts(job: SyncJob) {
        leaveThen {
            val session = ConflictSession(job, viewModelScope) { text -> details = text }
            page = SyncPage.Conflicts(session)
            session.load()
        }
    }

    fun openConflictsById(jobId: String) {
        viewModelScope.launch {
            loadJobs(showLoading = false)
            val job = jobs.firstOrNull { it.id == jobId }
            if (job == null) {
                Snackbars.show("Sync-Job nicht gefunden")
            } else {
                if (job.state?.problem != null || job.state?.loadError != null) {
                    leaveThen { page = SyncPage.Jobs; check(job) }
                } else { openConflicts(job) }
            }
        }
    }

    /** Leaving the list stores pending resolutions; on failure the page stays with [Erneut versuchen]. */
    fun closeConflicts(session: ConflictSession) {
        session.finish { page = SyncPage.Jobs }
    }

    /** Closes the conflict list without storing pending resolutions (after a failed save). */
    fun abandonConflicts() {
        page = SyncPage.Jobs
    }

    fun openMerge(session: ConflictSession, conflict: SyncConflict) {
        lateinit var merge: MergeSession
        // Back to the list only while this merge is still shown; the user may have moved on.
        merge = MergeSession(session, conflict, viewModelScope) {
            if ((page as? SyncPage.Merge)?.merge === merge) page = SyncPage.Conflicts(session)
        }
        page = SyncPage.Merge(merge)
        merge.load()
    }
}


/** Pure mapping consumed by Compose and by the JVM mapping check. No local job registration. */
internal fun mapPartners(reply: SyncPartners): List<PartnerRow> =
    reply.items.map { partner ->
        val direction = when (partner.direction ?: partner.job?.direction) {
            SyncJob.DIRECTION_BOTH -> "Hier ↔ andere Seite"
            SyncJob.DIRECTION_A_TO_B -> "Hier → andere Seite"
            SyncJob.DIRECTION_B_TO_A -> "Andere Seite → hier"
            else -> "Richtung unbekannt"
        }
        val pending = partner.pending.map { command ->
            val kind = (command.action["kind"] as? JsonPrimitive)?.contentOrNull
            val label = when (kind) {
                "run" -> "Ausführen"
                "cancel" -> "Abbrechen"
                "confirm_block" -> "Sicherheitsstopp bestätigen"
                "set_enabled" -> if (command.action["enabled"] == JsonPrimitive(true)) "Fortsetzen" else "Pausieren"
                "edit" -> "Bearbeiten"
                "delete" -> "Löschen"
                else -> "Unbekannter Befehl"
            }
            "$label · ${command.request_id}"
        }
        val results = partner.results.map { result ->
            val verdict = if (result.ok) "Angenommen" else "Abgelehnt"
            "$verdict · ${result.request_id}${if (result.message.isBlank()) "" else ": ${result.message}"}"
        }
        PartnerRow(partner, direction, pending, results)
    }

internal data class PartnerRow(
    val partner: SyncPartner,
    val direction: String,
    val pending: List<String>,
    val results: List<String>,
) {
    fun rules(direction: String): SyncPartnerEditRules = partner.editRules[direction] ?: SyncPartnerEditRules()
}
