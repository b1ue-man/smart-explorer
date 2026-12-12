package app.smartexplorer.android.api

import app.smartexplorer.android.api.SyncApi.failureText
import app.smartexplorer.android.api.SyncApi.resultAs
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.TaskInfo
import app.smartexplorer.android.service.TaskKeeper
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

// Project Sync (plan C7 „Android“, M10): the bridge domain `project.*`
// (`native/crates/mobile/src/mobile/os/shared/domains/project.rs`). Requests use camelCase
// arguments; the answers are the engine's reports with their snake_case field names, hence the
// @SerialName annotations. Defaults keep decoding tolerant.

/** One line of `project.list`. [role] is `hub` or `member`; [state] the phase of the work state. */
@Serializable
data class ProjectSummary(
    val id: String = "",
    val name: String = "",
    val role: String = ProjectApi.ROLE_HUB,
    val folder: String = "",
    val state: String = ProjectApi.PHASE_IDLE,
    val goal: String? = null,
    @SerialName("work_folders") val workFolders: List<String> = emptyList(),
    val devices: Int = 0,
)

/** `WorkState`: [phase] `idle|active|submitting|submitted|conflicts` plus the fields of that phase. */
@Serializable
data class ProjectWorkState(
    val phase: String = ProjectApi.PHASE_IDLE,
    val seq: Long? = null,
    val goal: String? = null,
    val reason: String? = null,
    @SerialName("since_ms") val sinceMs: Long? = null,
    val conflicts: List<ProjectConflict> = emptyList(),
    /** A resolution of this member waits for the end of the hub's order. */
    @SerialName("waiting_for_hub") val waitingForHub: Boolean = false,
)

/** One open conflict of a submit or a background run (plan C5). */
@Serializable
data class ProjectConflict(
    /** Work folder relative to the project folder (`.` = the whole folder). */
    val folder: String = "",
    /** Path relative to the work folder. */
    val path: String = "",
    @SerialName("device_id") val deviceId: String = "",
    @SerialName("device_label") val deviceLabel: String = "",
    val detail: String = "",
    /** A `both` resolution that stopped after its first write. */
    val interrupted: String? = null,
) {
    /** Path relative to the project folder, what `project.resolve` takes. */
    val projectPath: String get() = if (folder.isEmpty() || folder == ".") path else "$folder/$path"
}

/** Freeze state of one of the hub's pairs under the running order; [state] `confirmed|pending`. */
@Serializable
data class ProjectPair(
    @SerialName("job_id") val jobId: String = "",
    @SerialName("device_id") val deviceId: String = "",
    val folder: String = "",
    val state: String = "",
    val cause: String? = null,
)

/** The hub's answer to a member's order: [confirmed] = the hub holds the member's pairs. */
@Serializable
data class ProjectHubAnswer(
    @SerialName("order_seq") val orderSeq: Long = 0,
    val confirmed: Boolean = false,
    val cause: String = "",
)

/** What the hub last validly read of a member. */
@Serializable
data class ProjectSeen(
    val frozen: Boolean = false,
    val goal: String = "",
    val left: Boolean = false,
)

/** A device of the project as this device sees it; [connection] is a display text. */
@Serializable
data class ProjectDevice(
    @SerialName("device_id") val deviceId: String = "",
    val label: String = "",
    val hub: Boolean = false,
    val connection: String = "",
    val seen: ProjectSeen? = null,
    val answer: ProjectHubAnswer? = null,
)

/** Result of a request or of the hub's own submit. */
@Serializable
data class ProjectResult(
    val kind: String = "",
    val ok: Boolean = false,
    val text: String = "",
    @SerialName("at_ms") val atMs: Long = 0,
    val waiting: Boolean = false,
)

/** Shares of the project folder (plan C8); every text names its next step. */
@Serializable
data class ProjectShares(
    val missing: List<String> = emptyList(),
    @SerialName("other_writers") val otherWriters: List<String> = emptyList(),
    @SerialName("other_readers") val otherReaders: List<String> = emptyList(),
    val warnings: List<String> = emptyList(),
)

/** `project.status` (engine `ProjectStatus`). */
@Serializable
data class ProjectStatus(
    val id: String = "",
    val name: String = "",
    val role: String = ProjectApi.ROLE_HUB,
    val folder: String = "",
    /** Display name of the hub. */
    val hub: String = "",
    @SerialName("work_folders") val workFolders: List<String> = emptyList(),
    val rules: List<String> = emptyList(),
    @SerialName("cache_minutes") val cacheMinutes: Int = 0,
    val state: ProjectWorkState = ProjectWorkState(),
    val pairs: List<ProjectPair> = emptyList(),
    /** No other device writes into the work folders any more. */
    @SerialName("host_quiet") val hostQuiet: Boolean = false,
    val devices: List<ProjectDevice> = emptyList(),
    @SerialName("hub_answer") val hubAnswer: ProjectHubAnswer? = null,
    val results: List<ProjectResult> = emptyList(),
    val conflicts: List<ProjectConflict> = emptyList(),
    /** Safety stops of the project's setups: only the user confirms them. */
    val blocked: List<String> = emptyList(),
    val shares: ProjectShares = ProjectShares(),
    val ambiguous: List<String> = emptyList(),
    val overlapping: List<String> = emptyList(),
    @SerialName("hub_setups") val hubSetups: List<String> = emptyList(),
    val refused: List<String> = emptyList(),
    val warnings: List<String> = emptyList(),
    /** A hub in `submitting` whose submit no process runs any more: „Abgeben“ resumes it (R4-B-02). */
    @SerialName("submit_interrupted") val submitInterrupted: Boolean = false,
) {
    val isHub: Boolean get() = role == ProjectApi.ROLE_HUB

    /** The open conflicts: the work file's list, else those of the `conflicts` phase. */
    val openConflicts: List<ProjectConflict> get() = conflicts.ifEmpty { state.conflicts }
}

/** Result of a `project.start` task. */
@Serializable
data class ProjectStartReport(
    val joined: Boolean = false,
    val state: ProjectWorkState = ProjectWorkState(),
    @SerialName("host_quiet") val hostQuiet: Boolean = false,
    @SerialName("hub_answer") val hubAnswer: ProjectHubAnswer? = null,
    @SerialName("awaited_holders") val awaitedHolders: List<String> = emptyList(),
    val notes: List<String> = emptyList(),
    @SerialName("reread_hint") val rereadHint: String = "",
)

/** Result of a `project.submit` task. */
@Serializable
data class ProjectSubmitReport(
    val skipped: List<String> = emptyList(),
    val blocked: List<String> = emptyList(),
    val conflicts: List<ProjectConflict> = emptyList(),
    val state: ProjectWorkState = ProjectWorkState(),
    val result: ProjectResult? = null,
    val notes: List<String> = emptyList(),
)

/** Result of a `project.resolve` task; a refusal is [ok] = false with its [text]. */
@Serializable
data class ProjectResolveReport(
    val path: String = "",
    val ok: Boolean = false,
    val text: String = "",
    val state: ProjectWorkState = ProjectWorkState(),
    val conflicts: List<ProjectConflict> = emptyList(),
)

/** `project.join` and `project.add_member`: what is missing in the shares, and hints. */
@Serializable
data class ProjectMemberReport(
    val shares: ProjectShares = ProjectShares(),
    val hints: List<String> = emptyList(),
)

/** `project.leave`: [dissolved] on the hub (the whole project), else this device left. */
@Serializable
data class ProjectLeaveReport(
    val dissolved: Boolean = false,
    @SerialName("removed_setups") val removedSetups: Int = 0,
    val hints: List<String> = emptyList(),
)

/** `project.cleanup`: removed leftovers of projects no longer on this device. */
@Serializable
data class ProjectCleanupReport(
    @SerialName("removed_setups") val removedSetups: List<String> = emptyList(),
    @SerialName("removed_marks") val removedMarks: List<String> = emptyList(),
    val notes: List<String> = emptyList(),
)

object ProjectApi {
    const val ROLE_HUB = "hub"
    const val PHASE_IDLE = "idle"
    const val PHASE_ACTIVE = "active"
    const val PHASE_SUBMITTING = "submitting"
    const val PHASE_SUBMITTED = "submitted"
    const val PHASE_CONFLICTS = "conflicts"

    /** Values of `keep` in [resolve]. */
    const val KEEP_THIS = "this"
    const val KEEP_OTHER = "other"
    const val KEEP_BOTH = "both"

    suspend fun list(): List<ProjectSummary> = Core.request<List<ProjectSummary>>("project.list")

    /**
     * The status: the hub answers at once (an interrupted submit only shows as
     * [ProjectStatus.submitInterrupted], [submit] resumes it), a member runs a task that reads the
     * hub's answer over Share; this waits for it. Throws [CoreException] on failure.
     */
    suspend fun status(project: String): ProjectStatus {
        val answer = Core.request<StatusAnswer>("project.status", projectArgs(project))
        answer.status?.let { return it }
        val taskId = answer.taskId ?: throw CoreException("internal", "Projektstatus ohne Antwort")
        val end = SyncApi.awaitTask(taskId)
        if (end.state != "done") throw CoreException("project_failed", end.failureText())
        return end.resultAs<ProjectStatus>() ?: throw CoreException("internal", "Projektstatus unlesbar")
    }

    /** Creates a project in [folder] (absolute) with this device as hub. */
    suspend fun create(name: String, folder: String, workFolders: List<String>) {
        Core.call("project.create", buildJsonObject {
            put("name", name)
            put("folder", folder)
            put("workFolders", Core.json.encodeToJsonElement(workFolders))
        })
    }

    /**
     * Joins the project of the Direct contact [contactId]: [hubFolder] is the hub's project folder
     * as Share location (`share://direct/<contact>/<export>/<path>`), [folder] this device's folder.
     */
    suspend fun join(contactId: String, hubFolder: String, folder: String): ProjectMemberReport =
        Core.request<ProjectMemberReport>("project.join", buildJsonObject {
            put("contact", contactId)
            put("hubFolder", hubFolder)
            put("folder", folder)
        })

    /** Hub: takes the member behind [contactId] in; [memberFolder] `null` = found in its exports. */
    suspend fun addMember(project: String, contactId: String, memberFolder: String?): ProjectMemberReport =
        Core.request<ProjectMemberReport>("project.add_member", buildJsonObject {
            put("project", project)
            put("contact", contactId)
            memberFolder?.let { put("memberFolder", it) }
        })

    /** Hub: removes the member [device] (device ID or name). */
    suspend fun removeMember(project: String, device: String) {
        Core.call("project.remove_member", buildJsonObject {
            put("project", project)
            put("device", device)
        })
    }

    /** Member: leaves the project; hub: dissolves it. The folders stay unchanged. */
    suspend fun leave(project: String): ProjectLeaveReport =
        Core.request<ProjectLeaveReport>("project.leave", projectArgs(project))

    /** Hub: the active work folders (refused during an order). */
    suspend fun setFolders(project: String, folders: List<String>) {
        Core.call("project.folders", buildJsonObject {
            put("project", project)
            put("folders", Core.json.encodeToJsonElement(folders))
        })
    }

    /** Hub: the sync rules in gitignore form (refused during an order). */
    suspend fun setRules(project: String, rules: List<String>) {
        Core.call("project.rules", buildJsonObject {
            put("project", project)
            put("rules", Core.json.encodeToJsonElement(rules))
        })
    }

    /** Hub: lifetime of a fetched remote file in the read cache, in minutes. */
    suspend fun setCacheMinutes(project: String, minutes: Int) {
        Core.call("project.cache", buildJsonObject {
            put("project", project)
            put("minutes", minutes)
        })
    }

    suspend fun cleanup(): ProjectCleanupReport = Core.request<ProjectCleanupReport>("project.cleanup")

    /** Starts a work order; returns the task id (result [ProjectStartReport]). */
    suspend fun start(project: String, goal: String, reason: String): String =
        taskOf("project.start", buildJsonObject {
            put("project", project)
            put("goal", goal)
            put("reason", reason)
        })

    /** Submits the order; returns the task id (result [ProjectSubmitReport]). */
    suspend fun submit(project: String): String = taskOf("project.submit", projectArgs(project))

    /**
     * Resolves the conflict at [path] (relative to the project folder): [keep] one of [KEEP_THIS],
     * [KEEP_OTHER], [KEEP_BOTH]; [device] names the other device on the hub. Returns the task id
     * (result [ProjectResolveReport]).
     */
    suspend fun resolve(project: String, path: String, keep: String, device: String?): String =
        taskOf("project.resolve", buildJsonObject {
            put("project", project)
            put("path", path)
            put("keep", keep)
            device?.let { put("device", it) }
        })

    /** Waits for a task of this API and returns its end; see [SyncApi.awaitTask]. */
    suspend fun awaitTask(taskId: String): TaskInfo = SyncApi.awaitTask(taskId)

    private suspend fun taskOf(method: String, args: JsonObject): String {
        val id = Core.request<TaskRef>(method, args).taskId
        // Start and submit wait for other devices and run syncs: keep the CPU awake meanwhile.
        TaskKeeper.keepCpuAwake(id)
        return id
    }

    private fun projectArgs(project: String): JsonObject = buildJsonObject { put("project", project) }

    @Serializable
    private data class TaskRef(val taskId: String)

    @Serializable
    private data class StatusAnswer(val status: ProjectStatus? = null, val taskId: String? = null)
}
