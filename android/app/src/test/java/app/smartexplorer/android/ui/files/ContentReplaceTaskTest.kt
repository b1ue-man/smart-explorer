package app.smartexplorer.android.ui.files

import app.smartexplorer.android.api.ContentEvent
import app.smartexplorer.android.api.ContentLine
import app.smartexplorer.android.api.ContentPoll
import app.smartexplorer.android.api.ContentSearchQuery
import app.smartexplorer.android.api.DiscardResult
import app.smartexplorer.android.api.ReplaceHistory
import app.smartexplorer.android.api.ReplaceHit
import app.smartexplorer.android.api.ReplacePoll
import app.smartexplorer.android.api.ReplaceTargets
import app.smartexplorer.android.api.UndoRename
import app.smartexplorer.android.api.UndoResult
import app.smartexplorer.android.api.UndoSkipped
import app.smartexplorer.android.core.Core
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * "In Dateien ersetzen" (api.md §4.14 `search.content.replace.*`): the hit lines a selection
 * takes, "Aus dem Ergebnis entfernen", the confirmation text and the outcome built from
 * `search.content.replace.poll` answers.
 */
class ContentReplaceTaskTest {
    private fun hit(line: Long, text: String, vararg ranges: Pair<Int, Int>, context: Boolean = false, truncated: Boolean = false) =
        ContentLine(line = line, text = text, ranges = ranges.map { listOf(it.first, it.second) }, truncated = truncated, context = context)

    private fun hits(rel: String, vararg lines: ContentLine, size: Long = 10, mtime: Long = 1_700) = ContentEvent(
        type = "hits", rel = rel, location = "/storage/emulated/0/P/$rel", size = size, mtimeMs = mtime, lines = lines.toList(), last = true,
    )

    private fun sample(): ContentResults {
        val results = ContentResults(ContentSearchQuery(pattern = "foo", filters = "*.txt"), "/storage/emulated/0/P")
        results.apply(
            ContentPoll(
                events = listOf(
                    hits("a.txt", hit(1, "foo", 0 to 3), hit(2, "davor", context = true), hit(3, "foo foo", 0 to 3, 4 to 7), size = 20, mtime = 5),
                    hits("b.txt", hit(9, "…lang foo…", 6 to 9, truncated = true)),
                    ContentEvent(type = "skipped", rel = "bild.dat", reason = "binary"),
                ),
                done = true,
            ),
        )
        return results
    }

    @Test
    fun replace_ui_task_hit_refs_take_selected_lines_and_files_without_context() {
        val results = sample()
        assertTrue(results.replaceable)
        // A line row: only that line; a file row: every hit line of the file, context lines passed over.
        val one = results.hitRefs(setOf("l:a.txt:2"))
        assertEquals(listOf(ReplaceHit("a.txt", 3, "foo foo", listOf(listOf(0, 3), listOf(4, 7)), false, 20, 5)), one)
        val file = results.hitRefs(setOf("f:a.txt", "l:a.txt:1"))
        assertEquals(listOf(1L, 3L), file.map { it.line })
        // A cut line carries no ranges (they count from the cut): the core replaces each match of the line.
        val cut = results.hitRefs(setOf("l:b.txt:0")).single()
        assertTrue(cut.truncated)
        assertEquals(emptyList<List<Int>>(), cut.ranges)
        assertEquals(listOf("a.txt", "a.txt", "b.txt"), results.allHitRefs().map { it.rel })
        assertEquals(4, ReplaceJob("/x", results.query, "bar", results.allHitRefs()).chosenPlaces)
        assertEquals(null, ReplaceJob("/x", results.query, "bar", null).chosenPlaces)
    }

    @Test
    fun replace_ui_task_dismiss_removes_lines_files_and_skipped_entries() {
        val results = sample()
        assertTrue(results.dismiss(setOf("l:a.txt:0")))
        assertEquals(listOf(2L, 3L), results.files[0].lines.map { it.line })
        // A file whose last hit line goes leaves the result; its context lines do not keep it.
        assertTrue(results.dismiss(setOf("l:a.txt:1")))
        assertEquals(listOf("b.txt"), results.files.map { it.rel })
        assertTrue(results.dismiss(setOf("s")))
        assertEquals(0, results.skipped.size)
        assertFalse(results.dismiss(setOf("l:fehlt.txt:0")))
        assertEquals("Suche „foo“ (1 Treffer in 1 Datei von 0 durchsuchten) [Normal]", results.header())
        assertTrue(results.dismiss(setOf("f:b.txt")))
        assertFalse(results.replaceable)
        // Files a replacement changed leave the search they came from.
        val again = sample()
        again.dropFiles(listOf("a.txt"))
        assertEquals(listOf("b.txt"), again.files.map { it.rel })
    }

    @Test
    fun replace_ui_task_only_finished_full_searches_are_replaceable() {
        val running = ContentResults(ContentSearchQuery(pattern = "x"))
        running.apply(ContentPoll(events = listOf(hits("a.txt", hit(1, "x", 0 to 1)))))
        assertFalse("the search still runs", running.replaceable)
        val names = ContentResults(ContentSearchQuery(pattern = "x", filesOnly = true))
        names.apply(ContentPoll(events = listOf(hits("a.txt", hit(1, "x", 0 to 1))), done = true))
        assertFalse("a file-name search names one hit per file", names.replaceable)
        val failed = ContentResults(ContentSearchQuery(pattern = "x"))
        failed.apply(ContentPoll(events = listOf(hits("a.txt", hit(1, "x", 0 to 1))), done = true, error = "kaputt"))
        assertFalse(failed.replaceable)
    }

    @Test
    fun replace_ui_task_confirmation_names_folder_filter_places_and_files() {
        val query = ContentSearchQuery(pattern = "foo", filters = "", respectIgnoreFiles = true)
        val ready = ReplaceStage.Ready(filesChanged = 2, replacements = 5, skipped = listOf(SkippedFile("c.txt", "/P/c.txt", "schreibgeschützt")))
        assertEquals(
            listOf(
                "Wirklich alle Vorkommen ersetzen in:",
                "/P",
                "Für Dateitypen: *.*",
                "Ignorierdateien (.gitignore) werden beachtet.",
                "5 Stellen in 2 Dateien durch „bar“ ersetzen?",
                "1 übersprungen (Gründe unten).",
                "Vor dem Überschreiben wird jede Datei gesichert; „Rückgängig“ stellt sie wieder her.",
            ),
            confirmLines(ReplaceJob("/P", query, "bar", null), ready),
        )
        val chosen = confirmLines(
            ReplaceJob("/P", ContentSearchQuery(pattern = "foo", filters = "*.kt"), "", listOf(ReplaceHit("a.kt", 1))),
            ReplaceStage.Ready(filesChanged = 1, replacements = 1, skipped = emptyList()),
        )
        assertEquals("Wirklich die ausgewählten Treffer ersetzen in:", chosen[0])
        assertEquals("Für Dateitypen: *.kt", chosen[2])
        assertEquals("1 Stelle in 1 Datei löschen (Ersetzen durch nichts)?", chosen[3])
    }

    @Test
    fun replace_ui_task_outcome_counts_skips_and_offers_undo_from_poll_answers() {
        val raw = """
            {"events":[
              {"type":"file","rel":"a.txt","location":"/P/a.txt","replacements":3},
              {"type":"skipped","rel":"c.txt","location":"/P/c.txt","reason":"seit der Suche geändert"},
              {"type":"file","rel":"b.txt","location":"/P/b.txt","replacements":1}
            ],"next":3,"files":7,"replacements":4,"done":true,"canceled":false,"error":null,
             "summary":{"filesSearched":7,"filesChanged":2,"replacements":4,"skipped":1,"undoId":"r-1"}}
        """.trimIndent()
        val poll = Core.json.decodeFromString(ReplacePoll.serializer(), raw)
        val job = ReplaceJob("/P", ContentSearchQuery(pattern = "foo", matchCase = true), "bar", null)
        val outcome = ReplaceOutcome(job)
        outcome.apply(ReplacePoll(events = poll.events.take(1), files = 2))
        assertEquals("Ersetzen „foo“ durch „bar“ (läuft: 3 Ersetzungen in 1 Datei, 2 durchsucht) [Normal: Groß/Klein]", outcome.header())
        assertEquals(UndoStage.Unavailable, outcome.undo)
        outcome.apply(ReplacePoll(events = poll.events.drop(1), next = 3, done = true, summary = poll.summary))
        assertEquals("Ersetzen „foo“ durch „bar“ (4 Ersetzungen in 2 Dateien von 7 durchsuchten, 1 übersprungen) [Normal: Groß/Klein]", outcome.header())
        assertEquals(listOf("a.txt" to 3L, "b.txt" to 1L), outcome.changed)
        assertEquals(listOf("c.txt: seit der Suche geändert"), outcome.skipped.map { "${it.rel}: ${it.reason}" })
        assertEquals(UndoStage.Available("r-1"), outcome.undo)
        outcome.undo = UndoStage.Done
        assertTrue(outcome.header().endsWith(" – rückgängig gemacht"))
        outcome.undo = UndoStage.Partly(listOf(SkippedFile("a.txt", "", "nicht zurückgesetzt: seit dem Ersetzen geändert")))
        assertTrue(outcome.header().endsWith(" – teilweise rückgängig gemacht, 1 nicht zurückgesetzt"))

        val canceled = ReplaceOutcome(ReplaceJob("/P", ContentSearchQuery(pattern = "x"), "y", listOf(ReplaceHit("a.txt", 1))))
        canceled.apply(ReplacePoll(events = poll.events.take(1), done = true, canceled = true))
        assertEquals("Ersetzen (Auswahl) „x“ durch „y“ (abgebrochen: 3 Ersetzungen in 1 Datei, 0 übersprungen) [Normal]", canceled.header())
    }

    @Test
    fun replace_ui_task_hit_json_carries_the_contract_fields() {
        val encoded = Core.json.encodeToJsonElement(ReplaceHit.serializer(), ReplaceHit("a/b.txt", 4, "x y", listOf(listOf(2, 3)), false, 9, 77)).jsonObject
        assertEquals(setOf("rel", "line", "text", "ranges", "truncated", "size", "mtimeMs"), encoded.keys)
        val query = Core.json.encodeToJsonElement(ContentSearchQuery.serializer(), ContentSearchQuery(pattern = "x", respectIgnoreFiles = true)).jsonObject
        assertEquals("true", query["respectIgnoreFiles"].toString())
        val undo = Core.json.decodeFromString(
            UndoResult.serializer(),
            """{"restored":["a.txt"],"skipped":[{"rel":"b.txt","reason":"seit dem Ersetzen geändert"}]}""",
        )
        assertEquals(listOf("a.txt"), undo.restored)
        assertEquals(UndoSkipped("b.txt", "seit dem Ersetzen geändert"), undo.skipped.single())
    }

    @Test
    fun replace_rest_task_history_carries_sizes_total_and_discard() {
        val raw = """
            {"entries":[
              {"undoId":"r-2","createdMs":0,"location":"/P","root":"/P","pattern":"foo","replacement":"bar","mode":"normal",
               "filesChanged":2,"replacements":3,"state":"applied","bytes":1572864},
              {"undoId":"r-1","createdMs":0,"location":"","root":"","pattern":"","replacement":"","mode":"normal",
               "filesChanged":0,"replacements":0,"state":"unreadable","bytes":12}
            ],"totalBytes":1572876}
        """.trimIndent()
        val history = Core.json.decodeFromString(ReplaceHistory.serializer(), raw)
        assertEquals(listOf(1_572_864L, 12L), history.entries.map { it.bytes })
        assertEquals(1_572_876L, history.totalBytes)
        assertEquals("2 Läufe, 1,5 MB insgesamt", totalLine(history))
        assertEquals("– – „foo“ → „bar“ in /P: 3 Stellen in 2 Dateien, angewendet, 1,5 MB", historyLine(history.entries[0]))
        assertEquals("r-1 – nicht lesbar (anderer Schlüssel oder beschädigt), 12 B", historyLine(history.entries[1]))
        assertTrue(undoable(history.entries[0]))
        assertFalse(undoable(history.entries[1]))
        assertFalse(undoable(history.entries[0].copy(state = "undone")))
        // An older core without sizes still decodes.
        val old = Core.json.decodeFromString(ReplaceHistory.serializer(), """{"entries":[{"undoId":"r-0"}]}""")
        assertEquals(0L, old.entries.single().bytes)
        assertEquals("1 Lauf, 0 B insgesamt", totalLine(old))
        val freed = Core.json.decodeFromString(DiscardResult.serializer(), """{"undoId":"r-2","bytes":1572864}""")
        assertEquals(DiscardResult("r-2", 1_572_864L), freed)
    }

    @Test
    fun replace_names_task_confirmation_names_renames_and_the_order() {
        val both = ReplaceTargets(content = true, fileNames = true, folderNames = true)
        val ready = ReplaceStage.Ready(
            filesChanged = 1,
            replacements = 2,
            skipped = emptyList(),
            names = 3,
            renames = listOf(RenamedEntry("foo_dir/foo2.md", "foo_dir/bar2.md", false), RenamedEntry("foo_dir", "bar_dir", true)),
        )
        assertEquals(
            listOf(
                "Wirklich alle Vorkommen ersetzen in:",
                "/P",
                "Für Dateitypen: *.*",
                "2 Stellen in 1 Datei durch „bar“ ersetzen?",
                "3 Namen von Dateien und Ordnern ändern (Treffer durch „bar“)?",
                "Reihenfolge: zuerst Inhalte (jede Datei gespeichert und neu gelesen), dann Namen (tiefste zuerst, jeder Ordner neu gelistet).",
                "Vor dem Überschreiben wird jede Datei gesichert und jede Umbenennung vermerkt; „Rückgängig“ nimmt zuerst die Umbenennungen, dann die Inhalte zurück.",
            ),
            confirmLines(ReplaceJob("/P", ContentSearchQuery(pattern = "foo"), "bar", null, both), ready),
        )
        assertEquals(listOf("Datei foo_dir/foo2.md → bar2.md", "Ordner foo_dir → bar_dir"), ready.renames.map { it.line })
        // Only names: no content line, "Ersetzen" is offered for renames alone.
        val namesOnly = ReplaceStage.Ready(filesChanged = 0, replacements = 0, skipped = emptyList(), names = 1)
        assertTrue(namesOnly.changes)
        assertFalse(ReplaceStage.Ready(0, 0, emptyList()).changes)
        val lines = confirmLines(
            ReplaceJob("/P", ContentSearchQuery(pattern = "foo"), "", null, ReplaceTargets(content = false, folderNames = true)),
            namesOnly,
        )
        assertEquals("1 Name von Ordnern kürzen (Treffer im Namen löschen)?", lines[3])
        assertEquals("Nur Namen: die Dateiinhalte bleiben unverändert.", lines[4])
        // Chosen hits replace only the content.
        assertEquals(ReplaceTargets.CONTENT, ReplaceJob("/P", ContentSearchQuery(pattern = "foo"), "bar", listOf(ReplaceHit("a.txt", 1))).targets)
    }

    @Test
    fun replace_names_task_outcome_counts_and_lists_renames_from_poll_answers() {
        val raw = """
            {"events":[
              {"type":"file","rel":"foo.txt","location":"/P/foo.txt","replacements":1},
              {"type":"renamed","location":"/P/foo_dir/bar2.md","relBefore":"foo_dir/foo2.md","relAfter":"foo_dir/bar2.md","folder":false,"replacements":1},
              {"type":"renamed","location":"/P/bar_dir","relBefore":"foo_dir","relAfter":"bar_dir","folder":true,"replacements":1}
            ],"next":3,"files":3,"replacements":1,"namesChanged":2,"done":true,"canceled":false,"error":null,
             "summary":{"filesSearched":3,"filesChanged":1,"replacements":1,"skipped":0,"namesChanged":2,"undoId":"r-3"}}
        """.trimIndent()
        val poll = Core.json.decodeFromString(ReplacePoll.serializer(), raw)
        assertEquals(2L, poll.namesChanged)
        val job = ReplaceJob("/P", ContentSearchQuery(pattern = "foo"), "bar", null, ReplaceTargets(fileNames = true, folderNames = true))
        val outcome = ReplaceOutcome(job)
        outcome.apply(poll)
        assertEquals("Ersetzen „foo“ durch „bar“ (1 Ersetzung in 1 Datei von 3 durchsuchten, 2 Umbenennungen, 0 übersprungen) [Normal]", outcome.header())
        assertEquals(listOf(RenamedEntry("foo_dir/foo2.md", "foo_dir/bar2.md", false), RenamedEntry("foo_dir", "bar_dir", true)), outcome.renames)
        assertEquals(2L, outcome.names)
        // A run without names keeps its header as before.
        val plain = ReplaceOutcome(ReplaceJob("/P", ContentSearchQuery(pattern = "foo"), "bar", null))
        plain.apply(ReplacePoll(events = poll.events.take(1), done = true))
        assertEquals("Ersetzen „foo“ durch „bar“ (1 Ersetzung in 1 Datei von 0 durchsuchten, 0 übersprungen) [Normal]", plain.header())
        // Files below a renamed folder leave the search result.
        val results = sample()
        results.apply(ContentPoll(events = listOf(hits("foo_dir/x.txt", hit(1, "foo", 0 to 3))), done = true))
        results.dropBelow(listOf("foo_dir"))
        assertEquals(listOf("a.txt", "b.txt"), results.files.map { it.rel })
    }

    @Test
    fun replace_names_task_history_and_undo_carry_the_renames() {
        val history = Core.json.decodeFromString(
            ReplaceHistory.serializer(),
            """{"entries":[{"undoId":"r-3","pattern":"foo","replacement":"bar","location":"/P","filesChanged":1,"replacements":1,
               "namesChanged":2,"state":"applied","bytes":12}],"totalBytes":12}""",
        )
        assertEquals("– – „foo“ → „bar“ in /P: 1 Stelle in 1 Datei, 2 Umbenennungen, angewendet, 12 B", historyLine(history.entries.single()))
        val undo = Core.json.decodeFromString(
            UndoResult.serializer(),
            """{"restored":["foo.txt"],"renamesUndone":[{"relAfter":"bar_dir","relBefore":"foo_dir"}],"skipped":[]}""",
        )
        assertEquals(UndoRename("bar_dir", "foo_dir"), undo.renamesUndone.single())
        assertEquals("Rückgängig: 1 Umbenennung zurückgenommen, 1 wiederhergestellt, 0 unverändert gelassen.", undoNotice(undo))
        // An older core without renames still decodes.
        assertEquals(emptyList<UndoRename>(), Core.json.decodeFromString(UndoResult.serializer(), """{"restored":[]}""").renamesUndone)
    }
}
