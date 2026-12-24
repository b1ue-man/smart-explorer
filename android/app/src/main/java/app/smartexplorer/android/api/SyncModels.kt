package app.smartexplorer.android.api

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonPrimitive

// Sync jobs, conflicts and the background worker DTOs (api.md §4.7). Field names follow api.md
// (camelCase); defaults keep decoding tolerant and `Core.json` encodes them on every request.

/** `sync.log`: complete lines of a job's live log from an offset (api.md). */
@Serializable
data class SyncLogChunk(
    val text: String = "",
    val next: Long = 0,
    val size: Long = 0,
    val restarted: Boolean = false,
    val verbose: Boolean = false,
)

/** One `{value, label}` pair of `sync.options`; `value` is the Rust enum's `as_str()`. */
@Serializable
data class SyncChoice(
    val value: String,
    val label: String = "",
)

/** `Job.calendar`; `weekday` is the desktop bitmask (bit0 = Mo … bit6 = So), `monthday` 1–31. */
@Serializable
data class SyncCalendar(
    val kind: String = "",
    val minuteOfDay: Int = 0,
    val weekday: Int = 0,
    val monthday: Int = 0,
)

@Serializable
data class SyncLastResult(
    val timeMs: Long = 0,
    val aToB: Int = 0,
    val bToA: Int = 0,
    val deleted: Int = 0,
    val conflicts: Int = 0,
    val errors: Int = 0,
    val note: String = "",
)

/** api.md `Job`; `schedule`, `lastResult` and `runningTask` are output only. */
@Serializable
data class SyncJob(
    val id: String = "",
    val name: String = "",
    val source: String = "",
    val target: String = "",
    val kind: String = KIND_FILES,
    val vaultSiteA: String = "",
    val vaultSiteB: String = "",
    val direction: String = DIRECTION_BOTH,
    val conflict: String = "",
    val deletePolicy: String = "",
    val compare: String = "",
    val versioning: String = "",
    val retainDays: Int = 0,
    val trigger: String = TRIGGER_MANUAL,
    val intervalMin: Int = 60,
    val calendar: SyncCalendar? = null,
    val rtDebounceSecs: Int = 0,
    val rtMaxLatencySecs: Long = 0,
    val rtPollSecs: Long = 60,
    val verifyIntervalSecs: Long = 3600,
    val verifyTargetSecs: Long = 86400,
    val includeHidden: Boolean = false,
    val ignore: List<String> = emptyList(),
    val enabled: Boolean = true,
    val runBefore: String = "",
    val runAfter: String = "",
    val runCleanup: String = "",
    val lastRun: Long = 0,
    val activeFromMin: Int = 0,
    val activeToMin: Int = 0,
    val catchUp: Boolean = false,
    val moveFiles: Boolean = false,
    val maxDelete: Int = 0,
    val maxDeletePct: Int = 0,
    val maxDeleteMin: Long = 0,
    val retainCount: Long = 0,
    val versionsLocation: String = "auto",
    val crossMounts: Boolean = false,
    val useRecycleBin: Boolean = false,
    /** "Bei Anschluss" pattern; Android offers no such trigger but keeps the stored value. */
    val connectMatch: String = "",
    val modifyWindowSec: Long = 0,
    val filterMinSizeKb: Long = 0,
    val filterMaxSizeKb: Long = 0,
    val filterMaxAgeDays: Long = 0,
    val filterMinAgeDays: Long = 0,
    val bwlimitKbps: Long = 0,
    val maxTransfers: Long = 0,
    val atomicCopy: Boolean = true,
    val verifyCopies: Boolean = false,
    val retries: Long = 0,
    val retryDelaySecs: Long = 2,
    val lastResult: SyncLastResult? = null,
    val schedule: String = "",
    val runningTask: String? = null,
    val state: SyncState? = null,
    val brokenConfig: String? = null,
    val partnerNotes: List<String> = emptyList(),
    val partnerHold: String? = null,
) {
    val isVault: Boolean
        get() = kind == KIND_VAULT

    companion object {
        const val KIND_FILES = "files"
        const val KIND_VAULT = "vault"
        const val DIRECTION_BOTH = "both"
        const val DIRECTION_A_TO_B = "a2b"
        const val DIRECTION_B_TO_A = "b2a"
        const val TRIGGER_MANUAL = "manual"
        const val TRIGGER_INTERVAL = "interval"
        const val TRIGGER_CALENDAR = "calendar"
        const val TRIGGER_REALTIME = "realtime"
        const val TRIGGER_STARTUP = "onstartup"
        const val TRIGGER_CONNECT = "onconnect"
        const val DELETE_NONE = "nodelete"
    }
}

/** `sync.options`: every choice list with display labels, plus the defaults of a new job. */
@Serializable
data class SyncOptions(
    val directions: List<SyncChoice> = emptyList(),
    val conflicts: List<SyncChoice> = emptyList(),
    val deletePolicies: List<SyncChoice> = emptyList(),
    val compares: List<SyncChoice> = emptyList(),
    val versionings: List<SyncChoice> = emptyList(),
    val versionsLocations: List<SyncChoice> = emptyList(),
    val triggers: List<SyncChoice> = emptyList(),
    val calendarKinds: List<SyncChoice> = emptyList(),
    val defaults: SyncJob = SyncJob(),
)

@Serializable
data class ConflictSide(
    val exists: Boolean = false,
    val size: Long = 0,
    val mtimeMs: Long = 0,
    val needsVariantChoice: Boolean = false,
    val variants: List<ConflictVariant> = emptyList(),
)

@Serializable
data class ConflictVariant(
    val id: String? = null,
    val size: Long = 0,
    val mtimeMs: Long = 0,
    val checksum: String = "",
)

/** One open conflict; [cid] is passed back to the core unchanged (its JSON type is the core's). */
@Serializable
data class SyncConflict(
    val cid: JsonPrimitive,
    val path: String = "",
    val a: ConflictSide? = null,
    val b: ConflictSide? = null,
    val text: Boolean = false,
    val pendingMerge: Boolean = false,
) {
    /** Stable key for lists (the JSON form of [cid]). */
    val key: String get() = cid.toString()
}

@Serializable
data class SyncConflicts(
    val available: Boolean = false,
    val items: List<SyncConflict> = emptyList(),
)

/** One line pair of the line merge (`linemerge::rows`); `null` = the line is missing on that side. */
@Serializable
data class MergeRow(
    val a: String? = null,
    val b: String? = null,
    val equal: Boolean = false,
    val takeA: Boolean = false,
    val takeB: Boolean = false,
)

@Serializable
data class MergeChoice(
    val takeA: Boolean,
    val takeB: Boolean,
)

/** `result` of a `sync.run` task. */
@Serializable
data class SyncRunResult(
    val summary: String = "",
    val aToB: Int = 0,
    val bToA: Int = 0,
    val deleted: Int = 0,
    val conflicts: Int = 0,
    val errors: Int = 0,
    val omitted: String? = null,
    val blocked: Boolean = false,
)

/** `result` of a `sync.mirror` task. */
@Serializable
data class MirrorResult(
    val summary: String = "",
    val copied: Long = 0,
    val skipped: Long = 0,
    val errors: Long = 0,
    val omitted: String? = null,
)

/** A job the supervisor did not admit to a catch-up run, with its reason. */
@Serializable
data class CatchUpSkip(
    val jobId: String = "",
    val jobName: String = "",
    val reason: String = "",
)

/** `result` of a `bg.catchUp` task (`kind == "catchup"`). */
@Serializable
data class CatchUpResult(
    val admitted: Int = 0,
    val skipped: List<CatchUpSkip> = emptyList(),
    val failed: Int = 0,
    val retrySuggested: Boolean = false,
    val message: String? = null,
)

/** `bg.status`. */
@Serializable
data class BgStatus(
    val syncEnabled: Boolean = false,
    val daemonRunning: Boolean = false,
    val heartbeatAgeSecs: Long? = null,
    val paused: Boolean = false,
    /** `null` while paused = paused without end. */
    val pausedUntilMs: Long? = null,
    val autopauseBattery: Boolean = false,
    val autopauseMetered: Boolean = false,
    val cadenceSecs: Int = 0,
    val catchUpRunning: Boolean = false,
    val lastCatchUpMs: Long? = null,
    /** Display name of the job the daemon runs right now. */
    val activeJob: String? = null,
    val nextScheduledRunMs: Long? = null,
    val lastCatchUpResult: LastCatchUpResult? = null,
    val storageAccess: Boolean? = null,
)

/**
 * `sys.hostState` arguments. [foreground] also switches the Share connection into its idle mode
 * while the UI is not visible; [deferScheduling] keeps the daemon from starting its own scheduled
 * jobs (start, interval, calendar, real-time, connect) – only `bg.catchUp` runs them then (spec A6).
 * [screenOn] and [foreground] also reach the vault sessions: screen off and the time in the
 * background lock vaults by their settings (VLT-M4).
 */
data class HostStateArgs(
    val powerSave: Boolean,
    val metered: Boolean,
    val wifi: Boolean,
    val charging: Boolean,
    val foreground: Boolean,
    val deferScheduling: Boolean,
    val storageAccess: Boolean = false,
    val screenOn: Boolean = true,
)

/**
 * `sync.clearHashCache` (api.md §4.7): [cleared] is true when every process that holds file digests
 * was cleared; [summary] names what was and what was not cleared (German, shown to the user).
 */
@Serializable
data class HashCacheClear(
    val cleared: Boolean = false,
    val summary: String = "",
)
