package app.smartexplorer.android.api

import app.smartexplorer.android.core.Core
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

// "In Dateien ersetzen", api.md §4.14 (search.content.replace.*). Ranges are UTF-16 units of the
// line text the search delivered, as in search.content.poll.

/** A hit line of an earlier search that a replacement takes, exactly as the poll delivered it. */
@Serializable
data class ReplaceHit(
    val rel: String,
    val line: Long,
    val text: String = "",
    val ranges: List<List<Int>> = emptyList(),
    /** A cut line: the core replaces every match of that line. */
    val truncated: Boolean = false,
    val size: Long = 0,
    val mtimeMs: Long = 0,
)

/**
 * What a replacement changes (plan docs/plaene/2026-11-29-namen-sperre-mcp, D2): the content first,
 * then the names of files and folders, deepest first. Names only with every match ([hits] null).
 */
@Serializable
data class ReplaceTargets(
    val content: Boolean = true,
    val fileNames: Boolean = false,
    val folderNames: Boolean = false,
) {
    val names: Boolean
        get() = fileNames || folderNames

    companion object {
        /** Only the content (chosen hits; every run before the names). */
        val CONTENT = ReplaceTargets()
    }
}

/**
 * `file` (a file with [replacements] places), `skipped` (left unchanged, [reason] in German) or
 * `renamed` (a file or [folder] renamed from [relBefore] to [relAfter], the paths as they were at
 * the rename: deeper entries come first, so an entry's folders still have their old names then).
 */
@Serializable
data class ReplaceEventDto(
    val type: String,
    val rel: String = "",
    val location: String = "",
    val replacements: Long = 0,
    val reason: String? = null,
    val relBefore: String = "",
    val relAfter: String = "",
    val folder: Boolean = false,
)

@Serializable
data class ReplaceSummaryDto(
    val filesSearched: Long = 0,
    val filesChanged: Long = 0,
    val replacements: Long = 0,
    val skipped: Long = 0,
    /** Files and folders renamed (with a dry run: that would be renamed). */
    val namesChanged: Long = 0,
    /** The journal entry `search.content.replace.undo` restores; null when nothing was backed up. */
    val undoId: String? = null,
)

@Serializable
data class ReplacePoll(
    val events: List<ReplaceEventDto> = emptyList(),
    val next: Long = 0,
    val files: Long = 0,
    val replacements: Long = 0,
    val namesChanged: Long = 0,
    val done: Boolean = false,
    val canceled: Boolean = false,
    val error: String? = null,
    val summary: ReplaceSummaryDto? = null,
)

/**
 * One run of the replacement journal (newest first); [state] `running|applied|partly_undone|undone|unreadable`,
 * [bytes] what its encrypted backups take.
 */
@Serializable
data class ReplaceHistoryEntry(
    val undoId: String,
    val createdMs: Long = 0,
    val location: String = "",
    val root: String = "",
    val pattern: String = "",
    val replacement: String = "",
    val mode: String = "normal",
    val filesChanged: Long = 0,
    val replacements: Long = 0,
    /** Files and folders the run renamed (0 for a run from before the names). */
    val namesChanged: Long = 0,
    val state: String = "",
    val bytes: Long = 0,
)

/** A file "Rückgängig" left as it is (changed since the run), with the German reason. */
@Serializable
data class UndoSkipped(val rel: String, val reason: String = "")

/** A rename "Rückgängig" turned back: the entry at [relAfter] has its name [relBefore] again. */
@Serializable
data class UndoRename(val relAfter: String, val relBefore: String)

/** What `search.content.replace.undo` did: the renames first (in the order turned back), then the files. */
@Serializable
data class UndoResult(
    val restored: List<String> = emptyList(),
    val renamesUndone: List<UndoRename> = emptyList(),
    val skipped: List<UndoSkipped> = emptyList(),
)

/** The journal: its runs, newest first, and [totalBytes] it takes in all. */
@Serializable
data class ReplaceHistory(val entries: List<ReplaceHistoryEntry> = emptyList(), val totalBytes: Long = 0)

/** What `search.content.replace.discard` freed. */
@Serializable
data class DiscardResult(val undoId: String = "", val bytes: Long = 0)

object ReplaceApi {
    /**
     * Starts a replacement below [location]: every match ([hits] null) or the given hit lines of an
     * earlier search. [dryRun] only counts. [targets] chooses content and names (names only with
     * [hits] null). Returns the task id.
     */
    suspend fun start(
        location: String,
        query: ContentSearchQuery,
        replacement: String,
        hits: List<ReplaceHit>?,
        dryRun: Boolean,
        targets: ReplaceTargets = ReplaceTargets.CONTENT,
    ): String {
        val fields = Core.json.encodeToJsonElement(ContentSearchQuery.serializer(), query) as JsonObject
        val extra = buildMap<String, JsonElement> {
            put("location", JsonPrimitive(location))
            put("replacement", JsonPrimitive(replacement))
            put("selection", JsonPrimitive(if (hits == null) "all" else "hits"))
            put("dryRun", JsonPrimitive(dryRun))
            put("content", JsonPrimitive(targets.content))
            put("fileNames", JsonPrimitive(targets.fileNames))
            put("folderNames", JsonPrimitive(targets.folderNames))
            if (hits != null) {
                put("hits", JsonArray(hits.map { Core.json.encodeToJsonElement(ReplaceHit.serializer(), it) }))
            }
        }
        return Core.request<TaskRef>("search.content.replace.start", JsonObject(fields + extra)).taskId
    }

    suspend fun poll(taskId: String, since: Long): ReplacePoll = Core.request<ReplacePoll>(
        "search.content.replace.poll",
        buildJsonObject {
            put("taskId", taskId)
            put("since", since)
        },
    )

    suspend fun cancel(taskId: String) {
        Core.call("search.content.replace.cancel", buildJsonObject { put("taskId", taskId) })
    }

    /** Restores the backups of the run [undoId]; returns when every file is handled. */
    suspend fun undo(undoId: String): UndoResult =
        Core.request<UndoResult>("search.content.replace.undo", buildJsonObject { put("undoId", undoId) })

    suspend fun history(): List<ReplaceHistoryEntry> = journal().entries

    /** The runs of the journal with their sizes and the total. */
    suspend fun journal(): ReplaceHistory = Core.request<ReplaceHistory>("search.content.replace.history")

    /** Deletes the run [undoId] with its backups; there is no "Rückgängig" afterwards. */
    suspend fun discard(undoId: String): DiscardResult =
        Core.request<DiscardResult>("search.content.replace.discard", buildJsonObject { put("undoId", undoId) })
}
