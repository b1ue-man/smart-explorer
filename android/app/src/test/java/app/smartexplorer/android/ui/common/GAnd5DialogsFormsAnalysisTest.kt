package app.smartexplorer.android.ui.common

import androidx.compose.ui.window.SecureFlagPolicy
import app.smartexplorer.android.ui.analytics.AnalysisTab
import app.smartexplorer.android.ui.analytics.Tile
import app.smartexplorer.android.ui.analytics.TileKind
import app.smartexplorer.android.ui.analytics.Treemap
import app.smartexplorer.android.ui.analytics.scanMessages
import app.smartexplorer.android.ui.analytics.tileActionLabel
import app.smartexplorer.android.ui.analytics.tileHit
import app.smartexplorer.android.ui.analytics.tileNumbers
import app.smartexplorer.android.ui.files.secureDialogProperties
import app.smartexplorer.android.ui.onboarding.startupErrorText
import app.smartexplorer.android.ui.sync.canConfirmBlock
import app.smartexplorer.android.ui.sync.mirrorCanSave
import app.smartexplorer.android.ui.sync.mirrorSensitive
import app.smartexplorer.android.ui.viewer.FindBarValue
import app.smartexplorer.android.ui.viewer.TextViewRequest
import app.smartexplorer.android.ui.viewer.findFieldWidth
import app.smartexplorer.android.ui.viewer.findNotice
import app.smartexplorer.android.ui.viewer.sensitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GAnd5DialogsFormsAnalysisTest {
    @Test
    fun confirmationMirrorAndTextUseVisibleOrigins() {
        val local = "/storage/emulated/0/Notizen"
        val remote = "sftp://site/Notizen"
        assertEquals(SecureFlagPolicy.Inherit, secureDialogProperties(sensitive = false).securePolicy)
        assertEquals(SecureFlagPolicy.SecureOn, secureDialogProperties(sensitive = true).securePolicy)
        assertFalse(mirrorSensitive(local, remote))
        assertFalse(TextViewRequest(local, "vault://name").sensitive)
        for (origin in listOf("vault://site/Notizen", "zip://vault://site/Notizen.zip", "")) {
            assertTrue(mirrorSensitive(origin, remote))
            assertTrue(mirrorSensitive(local, origin))
            val top = TextViewRequest(origin, "Notiz.txt")
            assertTrue(top.sensitive)
            val host = secureDialogProperties(top.sensitive, usePlatformDefaultWidth = false)
            assertFalse(host.usePlatformDefaultWidth)
            assertEquals(SecureFlagPolicy.SecureOn, host.securePolicy)
            assertEquals(host.securePolicy, secureDialogProperties(top.sensitive).securePolicy)
        }
    }

    @Test
    fun decisionsPreserveStopKindsAndCompletedMirrorOnly() {
        for (kind in listOf("mass_delete", "delete_limit", "side_empty", "replica_missing")) {
            assertTrue(canConfirmBlock(kind))
        }
        for (kind in listOf(null, "", "unknown", "MASS_DELETE", "mass_delete ")) {
            assertFalse(canConfirmBlock(kind))
        }
        assertTrue(mirrorCanSave(true, "done"))
        assertFalse(mirrorCanSave(false, "done"))
        for (state in listOf(null, "queued", "running", "cancelled", "failed")) {
            assertFalse(mirrorCanSave(true, state))
        }
    }

    @Test
    fun startupAndScanPreserveEightyLinesAndFooterBudget() {
        val lines = (1..80).map { "Meldung $it: " + "langer Ordner/".repeat(12) + "Ende $it" }
        val message = lines.joinToString("\r\n\r\n")
        assertEquals(lines, scanMessages(message))
        assertTrue(scanMessages(null).isEmpty())
        assertTrue(startupErrorText(message).startsWith(message + "\n\nErneut versuchen"))
        val budget = frameBudget(height = 412, footer = 112, target = 48)
        assertEquals(300, budget.bodyHeight)
        assertFalse(budget.scrollTogether)
        assertTrue(frameBudget(height = 159, footer = 112, target = 48).scrollTogether)
        assertFalse(frameBudget(height = 160, footer = 112, target = 48).scrollTogether)
    }

    @Test
    fun choiceUsesWidestLabelAndSelectionSlotInEachSegment() {
        for (count in listOf(5, 2, 3, 4)) {
            val labels = List(count) { if (it == count - 1) 140 else 30 }
            val exact = (140 + 24 + 26) * count
            fun fits(width: Int) = segmentsFit(width, labels, padding = 24, mark = 26, minimum = 48)
            assertFalse(fits(328))
            assertFalse(fits(exact - 1))
            assertTrue(fits(exact))
            assertTrue(fits(exact + 1))
            assertFalse(fits(exact - 26 * count))
        }
        assertFalse(segmentsFit(95, listOf(1, 1), 0, 0, 48))
        assertEquals(listOf("Kacheln", "Größte Dateien", "Nach Dateityp"), AnalysisTab.entries.map { it.label })
    }

    @Test
    fun tinyTileAndListIdentifyTheSameRowWithoutBorrowingArea() {
        val color = TileKind.Folder.color
        val tiles = listOf(Tile(1, "gleich", 99L, color, true), Tile(0, "gleich", 1L, color, true))
        val cells = Treemap.squarify(tiles.map { it.size }, 328f, 240f)
        val small = cells.single { it.index == 1 }
        assertEquals(787.2f, small.width * small.height, 0.1f)
        val numbers = tileNumbers(tiles)
        assertEquals(mapOf(1 to 1, 0 to 2), numbers)
        for (cell in cells) {
            val row = tileHit(tiles, 328f, 240f, cell.left + cell.width / 2, cell.top + cell.height / 2)
            assertEquals(tiles[cell.index].row, row)
            assertEquals(cell.index + 1, numbers.getValue(requireNotNull(row)))
        }
        val label = tileActionLabel(2, "gleich", 1L, 100L)
        assertEquals("Kachel 2 öffnen: gleich · ${Format.size(1L)} · 1 %", label)
        val inert = listOf(Tile(0, "Schätzung", 99L, color, false), Tile(null, "weitere", 1L, color, false))
        for (cell in cells) {
            assertNull(tileHit(inert, 328f, 240f, cell.left + cell.width / 2, cell.top + cell.height / 2))
        }
    }

    @Test
    fun findBarMovesNavigationTogetherAndInvalidatesDirectionalNotice() {
        assertEquals(336, findFieldWidth(336, minimum = 190, navigation = 140, gap = 8))
        assertEquals(188, findFieldWidth(336, minimum = 188, navigation = 140, gap = 8))
        assertEquals("Nicht gefunden", findNotice(null, wrapped = false, backward = false))
        assertEquals("Zeile 2", findNotice(1L, wrapped = false, backward = true))
        assertEquals("Zeile 1 (Suche am Dateianfang fortgesetzt)", findNotice(0L, wrapped = true, backward = false))
        assertEquals("Zeile 80 (Suche am Dateiende fortgesetzt)", findNotice(79L, wrapped = true, backward = true))
        val hit = FindBarValue("Wort", regex = true, matchCase = true, notice = "Zeile 2")
        assertEquals(FindBarValue("Neu", regex = true, matchCase = true), hit.edited(pattern = "Neu"))
        assertEquals("", hit.edited(regex = false).notice)
        assertEquals("", hit.edited(matchCase = false).notice)
    }
}
