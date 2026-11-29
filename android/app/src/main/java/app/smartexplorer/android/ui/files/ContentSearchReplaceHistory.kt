package app.smartexplorer.android.ui.files

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.smartexplorer.android.api.ReplaceApi
import app.smartexplorer.android.api.ReplaceHistory
import app.smartexplorer.android.api.ReplaceHistoryEntry
import app.smartexplorer.android.api.UndoResult
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.ui.common.Format
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

// "Ersetzen-Verlauf" (api.md §4.14 `search.content.replace.history|undo|discard`, plan
// docs/plaene/2026-11-28-ersetzen-masken-shell, part E, R3): every run of the replacement journal,
// newest first, with what it replaced, its state and the size of its encrypted backups, the
// journal's total, and per run "Rückgängig" and "Verwerfen" (deletes the run with its backups).

/** Where the history stands. */
internal sealed interface HistoryStage {
    data object Loading : HistoryStage

    data class Ready(val history: ReplaceHistory) : HistoryStage

    data class Failed(val message: String) : HistoryStage
}

private fun stateText(state: String) = when (state) {
    "applied" -> "angewendet"
    "partly_undone" -> "teilweise rückgängig gemacht"
    "undone" -> "rückgängig gemacht"
    "unreadable" -> "nicht lesbar"
    else -> "unvollständig (läuft oder abgebrochen)"
}

/** `12.09.2026 14:03 – „foo“ → „bar“ in /P: 3 Stellen in 2 Dateien, 2 Umbenennungen, angewendet, 1,5 MB`. */
internal fun historyLine(entry: ReplaceHistoryEntry): String {
    if (entry.state == "unreadable") return "${entry.undoId} – nicht lesbar (anderer Schlüssel oder beschädigt), ${Format.size(entry.bytes)}"
    val places = if (entry.replacements == 1L) "Stelle" else "Stellen"
    val files = if (entry.filesChanged == 1L) "Datei" else "Dateien"
    val names = when (entry.namesChanged) {
        0L -> ""
        1L -> ", 1 Umbenennung"
        else -> ", ${entry.namesChanged} Umbenennungen"
    }
    return "${Format.dateTime(entry.createdMs)} – „${entry.pattern}“ → „${entry.replacement}“ in ${entry.location}: " +
        "${entry.replacements} $places in ${entry.filesChanged} $files$names, ${stateText(entry.state)}, ${Format.size(entry.bytes)}"
}

/** `3 Läufe, 4,5 MB insgesamt`. */
internal fun totalLine(history: ReplaceHistory): String {
    val runs = history.entries.size
    return "$runs ${if (runs == 1) "Lauf" else "Läufe"}, ${Format.size(history.totalBytes)} insgesamt"
}

/** `Rückgängig: 2 Umbenennungen zurückgenommen, 3 wiederhergestellt, 1 unverändert gelassen.` and the reasons. */
internal fun undoNotice(result: UndoResult): String {
    val left = result.skipped.take(20).joinToString("") { "\n${it.rel}: ${it.reason}" }
    val renames = result.renamesUndone.size
    val renameText = when (renames) {
        0 -> ""
        1 -> "1 Umbenennung zurückgenommen, "
        else -> "$renames Umbenennungen zurückgenommen, "
    }
    return "Rückgängig: $renameText${result.restored.size} wiederhergestellt, ${result.skipped.size} unverändert gelassen.$left"
}

/** "Rückgängig" makes sense for a run that changed files and is not fully undone. */
internal fun undoable(entry: ReplaceHistoryEntry) = entry.state in setOf("applied", "partly_undone", "running")

/** The history of the page; it runs in the view model's [scope] like the replacement. */
internal class ReplaceHistoryFlow(private val scope: CoroutineScope) {
    /** Null while the history is closed. */
    var stage by mutableStateOf<HistoryStage?>(null)
        private set
    var busy by mutableStateOf(false)
        private set

    /** The outcome of the last "Rückgängig" or "Verwerfen" (`error` true for a failure). */
    var notice by mutableStateOf<Pair<String, Boolean>?>(null)
        private set

    fun open() {
        notice = null
        reload()
    }

    fun close() {
        stage = null
    }

    private fun reload() {
        stage = HistoryStage.Loading
        scope.launch {
            stage = try {
                HistoryStage.Ready(ReplaceApi.journal())
            } catch (e: CoreException) {
                HistoryStage.Failed(e.message ?: e.kind)
            }
        }
    }

    fun undo(entry: ReplaceHistoryEntry) = act {
        val result = ReplaceApi.undo(entry.undoId)
        undoNotice(result)
    }

    fun discard(entry: ReplaceHistoryEntry) = act {
        val freed = ReplaceApi.discard(entry.undoId)
        "Lauf verworfen, ${Format.size(freed.bytes)} freigegeben."
    }

    private fun act(work: suspend () -> String) {
        if (busy) return
        busy = true
        scope.launch {
            notice = try {
                work() to false
            } catch (e: CoreException) {
                (e.message ?: e.kind) to true
            }
            busy = false
            if (stage != null) reload()
        }
    }
}
