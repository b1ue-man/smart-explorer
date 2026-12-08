package app.smartexplorer.android.core

/** Events delivered by `pollEvents` (api.md §3). */
sealed interface CoreEvent {
    /** Task progress (bundled, at most 4/s per task) and completion. */
    data class Task(val task: TaskInfo) : CoreEvent

    /** Share state changed: reload `share.status`. */
    data object Share : CoreEvent

    /** New incoming share request(s). */
    data class ShareRequest(val count: Int) : CoreEvent

    /** Sync jobs or their results changed: reload `sync.jobs`. */
    data object Jobs : CoreEvent
    data class SyncProblem(val jobId: String, val title: String, val text: String) : CoreEvent

    /** Project Sync changed (`project.*` actions): reload `project.list` and an open status. */
    data object Projects : CoreEvent

    /** An opened remote copy was changed locally: reload `fs.edits`. */
    data object Edits : CoreEvent

    /** The core wants a URL opened in the browser (OAuth). */
    data class OpenUrl(val url: String) : CoreEvent

    /** New entry for the error log. */
    data class Error(val action: String, val message: String) : CoreEvent

    /** Storage volumes changed. */
    data object Volumes : CoreEvent

    /**
     * The core asks to keep the CPU awake for [ms] (incoming Share activity, keep-alive work in
     * the background). The event pump takes the wake lock itself ([app.smartexplorer.android.system.WakeKeeper]).
     */
    data class Wake(val ms: Long) : CoreEvent
}

/** Start state of the core, see [Core.ready]. */
sealed interface CoreState {
    data object Starting : CoreState

    data object Ready : CoreState

    data class Failed(val message: String) : CoreState
}
