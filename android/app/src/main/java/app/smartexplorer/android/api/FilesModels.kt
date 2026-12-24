package app.smartexplorer.android.api

import app.smartexplorer.android.core.Crumb
import app.smartexplorer.android.core.Entry
import app.smartexplorer.android.core.Root
import kotlinx.serialization.Serializable

// Answers of api.md §4.2–§4.5 (camelCase, field names exactly as the contract). Shared types
// (Entry, Crumb, Root, FilterSpec, SortSpec, TaskInfo) come from core/.

/** `loc.roots` */
@Serializable
data class Roots(
    val storage: List<Root> = emptyList(),
    val favorites: List<Root> = emptyList(),
    val recent: List<Root> = emptyList(),
    val connections: List<Root> = emptyList(),
    val gdrive: Root? = null,
    val devices: List<Root> = emptyList(),
    val rooms: List<Root> = emptyList(),
    val trash: Root? = null,
)

@Serializable
data class FavoriteState(val favorite: Boolean)

/** `fs.list` */
@Serializable
data class Listing(
    val location: String,
    val title: String = "",
    val crumbs: List<Crumb> = emptyList(),
    val parent: String? = null,
    /** `local|sftp|ftp|ftps|webdav|smb|gdrive|share|zip|trash` */
    val backend: String = "local",
    val readOnly: Boolean = false,
    val canTrash: Boolean = false,
    val entries: List<Entry> = emptyList(),
    val totalBytes: Long = 0,
) {
    val isLocal: Boolean
        get() = backend == "local"
}

/** `fs.checkName` */
@Serializable
data class NameCheck(val problem: String? = null, val exists: Boolean = false)

/** `fs.conflicts` */
@Serializable
data class ConflictCheck(
    val names: List<String> = emptyList(),
    val choosable: Boolean = false,
    val folders: List<FolderCollision> = emptyList(),
)

@Serializable
data class FolderCollision(
    val source: String,
    val relative: String,
    val keepBoth: String = "",
    val keepBothSupported: Boolean = true,
    val existing: Boolean = true,
    val newFiles: Long = 0,
    val collidingFiles: Long = 0,
    /**
     * True when the previewed job applies the file rule "neuere ersetzen ältere" to the files of
     * merged folders: only then do the four counts below say what the transfer will do. Absent
     * (older bridge): false, the folder shows new and same-named files only.
     */
    val rule: Boolean = false,
    /** Of the same-named files: source newer (replaces), equal (skipped), target newer (kept), same time other size (both kept). */
    val newerFiles: Long = 0,
    val equalFiles: Long = 0,
    val targetNewerFiles: Long = 0,
    val conflictFiles: Long = 0,
    val samples: List<String> = emptyList(),
    val omitted: Long = 0,
    val omittedPaths: List<String> = emptyList(),
    val note: String? = null,
    val complete: Boolean = false,
    val counted: Boolean = false,
)

@Serializable
data class FolderPreviewResult(val folders: List<FolderCollision> = emptyList())

/** Every method that starts a task answers `{taskId}`. */
@Serializable
data class TaskRef(val taskId: String)

/** `fs.open` */
@Serializable
data class OpenTarget(val localPath: String, val mime: String? = null)

/** Result of the `fs.fetch` task. */
@Serializable
data class FetchResult(val localPath: String, val mime: String? = null, val editId: String = "")

/** Result of the `fs.materialize` task. */
@Serializable
data class MaterializeResult(val paths: List<String> = emptyList())

/** Result of the `fs.properties` task. */
@Serializable
data class PropertiesResult(
    val items: Long = 0,
    val files: Long = 0,
    val dirs: Long = 0,
    val bytes: Long = 0,
    val mtimeMs: Long? = null,
    val btimeMs: Long? = null,
    val location: String? = null,
)

/**
 * Result of the `fs.transfer` task. The last four count the decisions of the file rule "neuere
 * ersetzen ältere": older targets replaced, equal files skipped, newer targets kept, same-time files
 * of another size kept beside their counterpart.
 */
@Serializable
data class TransferResult(
    val files: Long = 0,
    val bytes: Long = 0,
    val errors: Long = 0,
    val omitted: Long = 0,
    val replaced: Long = 0,
    val skippedEqual: Long = 0,
    val keptNewer: Long = 0,
    val keptBoth: Long = 0,
) {
    /** The decisions as one line, `null` when the rule decided nothing. */
    fun ruleText(): String? {
        val parts = buildList {
            if (replaced > 0) add("$replaced neuere ersetzt")
            if (skippedEqual > 0) add("$skippedEqual gleiche übersprungen")
            if (keptNewer > 0) add("$keptNewer Ziel neuer behalten")
            if (keptBoth > 0) add("$keptBoth als Konflikt doppelt behalten")
        }
        return parts.takeIf { it.isNotEmpty() }?.joinToString(", ")
    }
}

/** Result of a failed `fs.uploadEdit` task: the remote file changed since opening ([conflict]). */
@Serializable
data class UploadConflict(val conflict: Boolean = false)

/** `fs.edits` */
@Serializable
data class EditInfo(
    val editId: String,
    val name: String,
    val location: String,
    val localPath: String,
    val modified: Boolean = false,
)

/** One shared content for `fs.import`; [fd] was detached from its ParcelFileDescriptor. */
@Serializable
data class ImportFile(val fd: Int, val name: String, val size: Long? = null)

/** `scan.validate` */
@Serializable
data class FilterCheck(val error: String? = null)

/** `scan.view` window. */
@Serializable
data class ScanView(
    val revision: Long = 0,
    val unchanged: Boolean = false,
    val entries: List<Entry> = emptyList(),
    val visibleTotal: Int = 0,
    val matches: Long = 0,
    val scanned: Long = 0,
    val truncated: Boolean = false,
    val issues: Int = 0,
)

/** `scan.issues`, `sys.*` style text answers. */
@Serializable
data class TextAnswer(val text: String = "")

/** `index.status` */
@Serializable
data class IndexStatus(
    /** `none|building|ready` */
    val state: String = "none",
    val count: Int = 0,
)

/** One `index.search` hit. */
@Serializable
data class FolderHit(val name: String, val path: String, val location: String, val score: Int = 0)

/** One `trash.list` entry. */
@Serializable
data class TrashItem(
    val id: String,
    val name: String,
    val originalLocation: String,
    val deletedMs: Long = 0,
    val size: Long = 0,
    val isDir: Boolean = false,
)

/** `trash.restore` */
@Serializable
data class RestoreResult(val restored: Int = 0, val renamed: Int = 0)

/** `trash.purge` */
@Serializable
data class PurgeResult(val removed: Int = 0)
