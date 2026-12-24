package app.smartexplorer.android.ui.files

import androidx.compose.ui.window.SecureFlagPolicy
import app.smartexplorer.android.api.EditInfo
import app.smartexplorer.android.ui.common.AdaptiveWidth
import app.smartexplorer.android.ui.common.adaptiveWidth
import app.smartexplorer.android.ui.common.compactHeader
import app.smartexplorer.android.ui.common.frameBudget
import app.smartexplorer.android.ui.common.isLowHeight
import app.smartexplorer.android.ui.common.remainingBottom
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GAnd1AdaptiveFilesTest {
    @Test
    fun a01VisibleSlotsAndWindowOriginsDoNotFollowFocus() {
        val vault = "vault://work/Vertrag"
        val local = "/storage/emulated/0/Download"
        val tabs = mapOf(51L to vault, 73L to local)
        val slots = listOf(51L, 73L)
        for (focus in 0..1) {
            val view = visibleFilePanes(true, slots, focus, tabs::get)
            assertEquals(listOf(0, 1), view.panes.map { it.index })
            assertTrue(view.anySensitive(::isSensitiveLocation))
        }
        val single = visibleFilePanes(false, slots, 1, tabs::get)
        assertEquals(1, single.panes.single().index)
        assertEquals(local, single.activeTab)
        assertEquals(SecureFlagPolicy.Inherit, fileWindowPolicy(single.anySensitive(::isSensitiveLocation)))
        assertEquals(SecureFlagPolicy.SecureOn, fileWindowPolicy(tabs.values.any(::isSensitiveLocation)))
        val unresolved = visibleFilePanes(true, listOf(42L, 51L), 1, tabs::get)
        assertNull(unresolved.panes.first().tab)
        assertEquals(1, unresolved.panes.last().index)
        assertTrue(unresolved.anySensitive(::isSensitiveLocation))
        assertTrue(sensitiveTab(local, vault, "vault"))
        assertTrue(sensitiveTab(vault, local, "local"))
        assertTrue(sensitiveTab(local, local, "vault"))
        assertFalse(sensitiveTab(local, local, "local"))
        assertTrue(isSensitiveLocation(null))
        assertTrue(isSensitiveLocation("zip://vault://work/archiv.zip!/"))
        assertFalse(isSensitiveLocation("/storage/emulated/0/vault://kein-tresor"))
        assertTrue(TransferRequest(listOf(local), vault, false).sensitive)
        assertTrue(TransferRequest(listOf(vault), local, false).sensitive)
        assertFalse(TransferRequest(listOf(local), local, false).sensitive)
    }

    @Test
    fun a04LocalWidthAndSeparatingFoldsKeepLogicalPaneIds() {
        val slots = listOf(33L, 71L)
        val locations = mapOf(33L to "sftp://alpha/same", 71L to "sftp://beta/same")
        val plans = listOf(839, 840, 915, 1200, 839).map { width ->
            val wide = adaptiveWidth(width) == AdaptiveWidth.Expanded
            val plan = filePanePlan(wide, (width - if (wide) 80 else 0).toFloat())
            assertEquals(locations[71L], visibleFilePanes(plan.sideBySide, slots, 1, locations::get).activeTab)
            plan
        }
        assertEquals(listOf(false, true, true, true, false), plans.map { it.sideBySide })
        assertEquals(listOf(false, false, false, true, false), plans.map { it.permanentPlaces })
        assertFalse(filePanePlan(true, 920f).permanentPlaces)
        assertTrue(filePanePlan(true, 921f).permanentPlaces)
        assertTrue(filePanePlan(true, 641f).sideBySide)
        assertTrue(filePanePlan(true, 640f).switchable)
        val folded = filePanePlan(true, 760f, FileFold(315f, 327f))
        assertTrue(folded.switchable)
        assertEquals(327f, folded.startPadding, 0f)
        assertEquals(33L, peerPaneId(if (folded.logicalSplit) 2 else 1, slots, 71L))
        assertNull(peerPaneId(1, slots, 71L))
        val separated = filePanePlan(true, 760f, FileFold(320f, 340f))
        assertTrue(separated.sideBySide)
        assertEquals(320f, separated.firstWidth)
        assertEquals(20f, separated.gap, 0f)
        assertEquals(260f, fileHeightPlan(480f, FileFold(250f, 260f)).toolsStart)
        assertTrue(scrollSelectionActions(287f))
        assertFalse(scrollSelectionActions(288f))
    }

    @Test
    fun a05DeepRowsKeepNameAndCollapseTarget() {
        for (depth in listOf(13, 100, Int.MAX_VALUE)) {
            val row = fileRowPlan(360f, depth, tree = true, menu = true, warning = true, icon = 40f, meta = 60f)
            assertEquals(16f + 48f + 48f + 20f + 56f, row.fixed, 0f)
            assertEquals(96f, 360f - row.fixed - row.indent, 0f)
            assertFalse(row.inlineMeta)
        }
        val narrow = fileRowPlan(244f, 13, true, true, true, 40f, 60f)
        assertFalse(narrow.showIcon)
        assertTrue(244f - narrow.fixed - narrow.indent >= 96f)
        assertTrue(fileRowPlan(360f, 1, true, true, false, 24f, 60f).inlineMeta)
        assertEquals(48, minFileRowDp(true))
        assertEquals(60, minFileRowDp(false))
    }

    @Test
    fun a06EditKeysSurviveReflowAndReserveFileAndPasteSpace() {
        val edits = (1..100).map { EditInfo("id-$it", "gleich.txt", "sftp://host/$it", "/cache/$it", true) }
        val keyed = edits.associateBy(::editRowKey)
        assertEquals(100, keyed.size)
        val lastKey = editRowKey(edits.last())
        assertEquals("id-100", edits.reversed().associateBy(::editRowKey).getValue(lastKey).editId)
        val limit = changesBudget(height = 412, head = 112, summary = 24, tools = 108, row = 60, target = 48)
        assertEquals(108, limit)
        assertTrue(412 - limit - 112 - 24 - 108 >= 60)
        assertEquals(0, changesBudget(351, 112, 24, 108, 60, 48))
        assertEquals(48, changesBudget(352, 112, 24, 108, 60, 48))
    }

    @Test
    fun a07PropertiesKeepAllPathsAndRejectLateResultsAfterReopen() {
        val locations = (1..200).map { "sftp://host-$it/Ordner mit Leerzeichen/β" }
        val request = PropertiesState("200 Elemente", emptyList(), locations, null)
        assertEquals(locations, pathClipboardText(request.locations).split('\n'))
        assertTrue(request.ownsRequest(request))
        assertFalse(request.copy().ownsRequest(request))
        assertEquals(listOf("name", "size", "mtime", "type"), SORT_KEYS.map { it.first })
        val normal = frameBudget(height = 320, footer = 112, target = 48)
        assertEquals(208, normal.bodyHeight)
        assertFalse(normal.scrollTogether)
        assertTrue(frameBudget(height = 135, footer = 112, target = 48).scrollTogether)
    }

    @Test
    fun a12FolderDeletionStartsDisabledAndResetsOnReopen() {
        val initial = initialDeleteSelection(canTrash = true)
        assertFalse(initial.permanent)
        assertFalse(initial.withFolders)
        assertEquals(0, initial.total(count = 0, countWithFolders = 2))
        val selected = initial.copy(withFolders = true)
        assertEquals(2, selected.total(count = 0, countWithFolders = 2))
        assertEquals(1, selected.total(count = 3, countWithFolders = 1))
        assertEquals(3, initial.total(count = 3, countWithFolders = 1))
        assertFalse(initialDeleteSelection(true).withFolders)
        assertTrue(initialDeleteSelection(false).permanent)
    }

    @Test
    fun a13ListEndUsesOnlyUnconsumedSystemAndImeInsets() {
        assertEquals(AdaptiveWidth.Compact, adaptiveWidth(599))
        assertEquals(AdaptiveWidth.Medium, adaptiveWidth(600))
        assertTrue(isLowHeight(479))
        assertFalse(isLowHeight(480))
        assertTrue(compactHeader(412, false))
        assertFalse(compactHeader(413, false))
        assertTrue(compactHeader(915, true))
        for (navigation in listOf(24, 48)) {
            assertEquals(navigation, remainingBottom(navigation, 0, 0))
            assertEquals(0, remainingBottom(navigation, 0, 80 + navigation))
            assertEquals(288, remainingBottom(navigation, 288, 0))
            assertEquals(288 - 80 - navigation, remainingBottom(navigation, 288, 80 + navigation))
            assertEquals(0, remainingBottom(navigation, 288, 288))
        }
    }
}
