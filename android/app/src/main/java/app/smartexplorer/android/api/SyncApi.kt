package app.smartexplorer.android.api

import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.TaskInfo
import app.smartexplorer.android.service.TaskKeeper
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

// Suspending wrappers for Sync jobs, conflicts and the background worker (api.md §4.7).
// Public DTO classes live in `SyncModels.kt`.

object SyncApi {
    /** Task kind of `bg.catchUp` runs; they never keep the task service alive. */
    const val KIND_CATCH_UP = "catchup"

    /** Bridge method of [clearHashCache]; `native/crates/mobile/src/mobile/os/shared/domains/mod.rs` routes it. */
    const val CLEAR_HASH_CACHE_METHOD = "sync.clearHashCache"

    suspend fun options(): SyncOptions = Core.request<SyncOptions>("sync.options")

    suspend fun jobs(): List<SyncJob> = Core.request<List<SyncJob>>("sync.jobs")

    internal suspend fun partners(): SyncPartners = Core.request<SyncPartners>("sync.partners")

    internal suspend fun partnerForEdit(partner: SyncPartner): SyncPartner? =
        Core.request<SyncPartners>("sync.partners", buildJsonObject {
            put("deviceId", partner.deviceId); put("id", partner.id); put("epoch", partner.epoch); put("editor", true)
        }).items.singleOrNull()

    internal suspend fun partnerOptions(): SyncOptions =
        Core.request<SyncOptions>("sync.options", buildJsonObject { put("partner", true) })

    internal suspend fun previewPartnerEdit(
        partner: SyncPartner,
        originalDraft: SyncJob,
        edited: SyncJob,
    ): SyncPartnerPreview {
        val before = Core.json.encodeToJsonElement(originalDraft) as JsonObject
        val after = Core.json.encodeToJsonElement(edited) as JsonObject
        val patch = JsonObject(after.filter { (key, value) -> before[key] != value })
        return Core.request<SyncPartnerPreview>("sync.validate", buildJsonObject {
            put("deviceId", partner.deviceId); put("id", partner.id); put("epoch", partner.epoch)
            put("partner", true); put("baseSeq", partner.seq); put("job", patch)
            partner.editBasis?.let { put("editBasis", it) }
        })
    }

    internal suspend fun partnerCommand(
        partner: SyncPartner,
        action: SyncPartnerAction,
        changes: List<SyncPartnerChange> = emptyList(),
    ) {
        Core.call("sync.partnerCommand", buildJsonObject {
            put("deviceId", partner.deviceId); put("id", partner.id); put("epoch", partner.epoch)
            put("action", action.value); put("seq", partner.seq)
            if (action == SyncPartnerAction.Confirm) partner.block?.let { put("kind", it) }
            if (action == SyncPartnerAction.Edit) {
                put("baseSeq", partner.seq)
                put("changes", Core.json.encodeToJsonElement(changes))
            }
        })
    }

    internal suspend fun partnerForget(partner: SyncPartner): String = Core.request<SyncPartnerForgotten>(
        "sync.partnerForget",
        buildJsonObject { put("deviceId", partner.deviceId); put("id", partner.id); put("epoch", partner.epoch) },
    ).message

    /** Forgets this device's file digests of the sync compare, in the app and in its background worker. */
    suspend fun clearHashCache(): HashCacheClear =
        Core.request<HashCacheClear>(CLEAR_HASH_CACHE_METHOD)

    /** Desktop validation; field name → message (empty = valid). */
    suspend fun validate(job: SyncJob): Map<String, String> =
        Core.request<Validation>("sync.validate", jobArgs(job)).errors

    /** Saves [job] (empty id = new) and returns the stored job. */
    suspend fun save(job: SyncJob): SyncJob = Core.request<SyncJob>("sync.save", jobArgs(job))

    suspend fun delete(id: String) {
        Core.call("sync.delete", buildJsonObject { put("id", id) })
    }

    suspend fun setEnabled(id: String, enabled: Boolean): SyncJob =
        Core.request<SyncJob>("sync.setEnabled", buildJsonObject {
            put("id", id)
            put("enabled", enabled)
        })

    /** Starts the job now; returns the task id. */
    suspend fun run(id: String): String = taskOf("sync.run", buildJsonObject { put("id", id) })

    suspend fun confirmBlock(id: String, block: SyncBlock) {
        Core.call("sync.confirmBlock", buildJsonObject { put("id", id); put("kind", block.kind) })
    }

    suspend fun versions(id: String): String = taskOf("sync.versions", buildJsonObject { put("id", id) })

    /** Lines of the job's live log from [from] (null: the last page). */
    suspend fun log(id: String, from: Long?): SyncLogChunk =
        Core.request<SyncLogChunk>("sync.log", buildJsonObject {
            put("id", id)
            from?.let { put("from", it) }
        })

    /** Log unchanged entries one by one from the next run on. */
    suspend fun setLogVerbose(id: String, verbose: Boolean) {
        Core.call("sync.setLogVerbose", buildJsonObject { put("id", id); put("verbose", verbose) })
    }

    suspend fun restoreVersion(id: String, version: SyncVersion, side: String? = null): String =
        taskOf("sync.restoreVersion", buildJsonObject {
            put("id", id); put("token", version.token)
            side?.let { put("side", it) }
        })

    /** One-way copy of new and changed files; nothing is deleted in [target]. */
    suspend fun mirror(source: String, target: String): String =
        taskOf("sync.mirror", buildJsonObject {
            put("source", source)
            put("target", target)
        })

    suspend fun conflicts(id: String): SyncConflicts =
        Core.request<SyncConflicts>("sync.conflicts", buildJsonObject { put("id", id) })

    /** Dry run that fills the conflict context of the job. */
    suspend fun checkConflicts(id: String): String = taskOf("sync.checkConflicts", buildJsonObject { put("id", id) })

    /** [choice] is `"a"` or `"b"`. */
    suspend fun resolve(id: String, cid: JsonPrimitive, choice: String, variantId: String? = null): String =
        taskOf("sync.resolve", buildJsonObject {
            put("id", id)
            put("cid", cid)
            put("choice", choice)
            variantId?.let { put("variantId", it) }
        })

    suspend fun skip(id: String, cid: JsonPrimitive) {
        Core.call("sync.skip", conflictArgs(id, cid))
    }

    /** Stores a changed baseline; throws when that fails (the caller offers a retry). */
    suspend fun finishConflicts(id: String) {
        Core.call("sync.finishConflicts", buildJsonObject { put("id", id) })
    }

    suspend fun mergeRows(id: String, cid: JsonPrimitive): List<MergeRow> =
        mergeRowsData(id, cid).rows

    suspend fun mergeRowsData(id: String, cid: JsonPrimitive): SyncMergeRows =
        Core.request<SyncMergeRows>("sync.mergeRows", conflictArgs(id, cid))

    suspend fun mergeApply(id: String, cid: JsonPrimitive, rows: List<MergeChoice>): String =
        taskOf("sync.mergeApply", buildJsonObject {
            put("id", id)
            put("cid", cid)
            put("rows", Core.json.encodeToJsonElement(rows))
        })

    suspend fun mergeKeepBoth(id: String, cid: JsonPrimitive): String = taskOf("sync.mergeKeepBoth", conflictArgs(id, cid))

    suspend fun mergeRetry(id: String, cid: JsonPrimitive): String = taskOf("sync.mergeRetry", conflictArgs(id, cid))

    /** Starts the embedded daemon if needed; waits up to 10 s in the core. */
    suspend fun ensureDaemon(): Boolean = Core.request<Running>("bg.ensureDaemon").running

    suspend fun status(): BgStatus = Core.request<BgStatus>("bg.status")

    suspend fun setSyncEnabled(enabled: Boolean) {
        Core.call("bg.setSyncEnabled", buildJsonObject { put("enabled", enabled) })
    }

    /** [seconds] = −1 pauses without end. */
    suspend fun pause(seconds: Long) {
        Core.call("bg.pause", buildJsonObject { put("seconds", seconds) })
    }

    suspend fun resume() {
        Core.call("bg.resume")
    }

    /** The desktop "Prüfintervall": 2–3600 seconds between the worker's checks. */
    suspend fun setCadence(seconds: Int) {
        Core.call("bg.setCadence", buildJsonObject { put("seconds", seconds) })
    }

    suspend fun setAutopause(battery: Boolean, metered: Boolean) {
        Core.call("bg.setAutopause", buildJsonObject {
            put("battery", battery)
            put("metered", metered)
        })
    }

    suspend fun log(maxBytes: Int): String = Core.request<LogText>("bg.log", buildJsonObject { put("maxBytes", maxBytes) }).text

    /** Catch-up run of the daemon; returns the task id (`kind == "catchup"`). */
    suspend fun catchUp(): String = taskOf("bg.catchUp", JsonObject(emptyMap()))

    suspend fun hostState(state: HostStateArgs) {
        Core.call("sys.hostState", buildJsonObject {
            put("powerSave", state.powerSave)
            put("metered", state.metered)
            put("wifi", state.wifi)
            put("charging", state.charging)
            put("foreground", state.foreground)
            put("deferScheduling", state.deferScheduling)
            put("storageAccess", state.storageAccess)
            put("screenOn", state.screenOn)
        })
    }

    suspend fun task(id: String): TaskInfo = Core.request<TaskInfo>("task.get", buildJsonObject { put("id", id) })

    suspend fun cancelTask(id: String) {
        Core.call("task.cancel", buildJsonObject { put("id", id) })
    }

    suspend fun cancelAllTasks() {
        Core.call("task.cancelAll")
    }

    /**
     * Waits until task [id] has ended and returns its final state. Task events keep [Core.tasks]
     * current; a `task.get` every [pollMs] covers a missed event.
     */
    suspend fun awaitTask(id: String, pollMs: Long = 15_000): TaskInfo {
        while (true) {
            val ended = withTimeoutOrNull(pollMs) {
                Core.tasks.mapNotNull { list -> list.firstOrNull { it.id == id } }.first { !it.isActive }
            }
            if (ended != null) return ended
            val fresh = task(id)
            if (!fresh.isActive) return fresh
        }
    }

    private suspend fun taskOf(method: String, args: JsonObject): String {
        val id = Core.request<TaskRef>(method, args).taskId
        if (method.startsWith("sync.")) TaskKeeper.keepCpuAwake(id)
        return id
    }

    private fun jobArgs(job: SyncJob): JsonObject = buildJsonObject { put("job", Core.json.encodeToJsonElement(job)) }

    private fun conflictArgs(id: String, cid: JsonPrimitive): JsonObject = buildJsonObject {
        put("id", id)
        put("cid", cid)
    }

    /** Decoded `result` of a finished task, or `null` when it is missing or has another shape. */
    inline fun <reified T> TaskInfo.resultAs(): T? {
        val element: JsonElement = result ?: return null
        return try {
            Core.json.decodeFromJsonElement<T>(element)
        } catch (e: IllegalArgumentException) {
            null
        }
    }

    /** First error of a task as display text (message, else the first path error). */
    fun TaskInfo.failureText(): String =
        message?.takeIf { it.isNotBlank() }
            ?: errors.firstOrNull()?.let { if (it.path.isBlank()) it.message else "${it.path}: ${it.message}" }
            ?: when (state) {
                "canceled" -> "Abgebrochen"
                else -> "Fehlgeschlagen"
            }

    /** Message of a [CoreException] (or any exception) for snackbars and logs. */
    fun Throwable.displayText(): String =
        message?.takeIf { it.isNotBlank() } ?: (this as? CoreException)?.kind ?: javaClass.simpleName

    @Serializable
    private data class TaskRef(val taskId: String)

    @Serializable
    private data class Running(val running: Boolean = false)

    @Serializable
    private data class LogText(val text: String = "")

    @Serializable
    private data class Validation(val errors: Map<String, String> = emptyMap())
}
