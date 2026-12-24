package app.smartexplorer.android.ui.vaults

import androidx.compose.runtime.mutableStateOf
import androidx.lifecycle.Lifecycle
import app.smartexplorer.android.api.SyncVersion
import app.smartexplorer.android.ui.common.frameBudget
import app.smartexplorer.android.ui.common.remainingBottom
import app.smartexplorer.android.ui.sync.RestoreSelection
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class GAnd2VaultsVersionsTest {
    @Test
    fun vaultSyncOnlySubmitsTheConfirmedTargetOfTheCurrentPicker() {
        val initial = VaultSyncDraft("source", "Name mit Leerzeichen ")
        assertEquals("both", initial.direction.value)
        assertEquals(listOf("both", "a2b", "b2a"), VaultSyncDirection.entries.map { it.value })
        val site = initial.copy(direction = VaultSyncDirection.FromCopy).site("S")
        val pending = site.openPicker()
        val first = requireNotNull(pending.pending)
        assertNull(first.with)
        assertNull(pending.submission())
        val canceled = pending.finishPicker(first, null)
        assertEquals(site, canceled)
        val confirmed = requireNotNull(canceled.submission())
        assertEquals("site", confirmed.confirmed.kind)
        assertEquals("S", confirmed.confirmed.with)
        assertEquals("b2a", confirmed.direction.value)
        assertSame(canceled, canceled.finishPicker(first, "late"))

        val reopened = canceled.openPicker()
        val second = requireNotNull(reopened.pending)
        assertNotSame(first, second)
        assertSame(reopened, reopened.finishPicker(first, "late"))
        assertNull(reopened.submission())
        val changedSource = VaultSyncDraft("source-2", "Zweiter Standort").openPicker()
        assertSame(changedSource, changedSource.finishPicker(second, "late"))

        // Literal strings, not parsed endpoints: identical suffixes must not lose their connection.
        for (locator in listOf("sftp://alpha/Ä/#1 ", "sftp://beta/Ä/#1 ", "gdrive://id/Ä/#1 ", "/local/Ä/#1 ")) {
            val location = reopened.finishPicker(second, locator)
            val request = requireNotNull(location.submission())
            assertEquals("source", request.source)
            assertEquals("location", request.confirmed.kind)
            assertEquals(locator, request.confirmed.with)
            val repick = location.openPicker()
            assertNull(repick.submission())
            assertEquals(location, repick.finishPicker(requireNotNull(repick.pending), null))
            val replica = location.site("S").replica().copy(name = "Neu", direction = VaultSyncDirection.ToCopy)
            assertEquals("replica", replica.confirmed.kind)
            assertNull(replica.confirmed.with)
            assertEquals("Name mit Leerzeichen ", request.name)
            assertEquals("b2a", request.direction.value)
            assertEquals(locator, request.confirmed.with)
        }
    }

    @Test
    fun restoreSubmitsTheDisplayedSideOncePerJobTokenAndOpening() {
        val legacy = SyncVersion(token = "archived", path = "Ordner/".repeat(400) + "Datei")
        val selection = RestoreSelection("job")
        selection.open(legacy)
        val initial = requireNotNull(selection.current)
        selection.choose(initial, "b")
        val chosen = requireNotNull(selection.current)
        assertSame(initial.opening, chosen.opening)
        assertEquals("Wiederherstellung: Ziel", chosen.destination)
        assertNull(selection.confirm(initial))
        selection.dismiss(chosen)
        assertNull(selection.confirm(chosen))

        selection.open(legacy)
        val reopened = requireNotNull(selection.current)
        assertNotSame(chosen.opening, reopened.opening)
        assertEquals("Wiederherstellung: Quelle", reopened.destination)
        selection.choose(chosen, "b")
        selection.dismiss(chosen)
        assertNull(selection.confirm(chosen))
        val request = requireNotNull(selection.confirm(reopened))
        assertEquals("job", request.jobId)
        assertSame(legacy, request.version)
        assertEquals("a", request.side)
        assertNull(selection.confirm(reopened))

        selection.open(legacy.copy(token = "explicit", side = "b"))
        val fixed = requireNotNull(selection.current)
        selection.choose(fixed, "a")
        assertEquals("Wiederherstellung: Ziel", fixed.destination)
        assertEquals("b", requireNotNull(selection.confirm(fixed)).side)
        val nextJob = RestoreSelection("job-2")
        nextJob.open(legacy)
        assertNull(nextJob.confirm(reopened))
        nextJob.choose(requireNotNull(nextJob.current), "b")
        val next = requireNotNull(nextJob.confirm(requireNotNull(nextJob.current)))
        assertEquals("job-2", next.jobId)
        assertEquals("b", next.side)
        assertEquals("a", request.side)
    }

    @Test
    fun vaultFormKeepsAUsableBodyOrScrollsTheWrappedActionsTogether() {
        // A08: 915 x 412 dp, IME 210 dp. Fixture assumption for 200% text: each
        // button measures 72 dp. This tests the real budget, not device rendering.
        val available = 412 - remainingBottom(safeBottom = 24, imeBottom = 210, consumedBottom = 0)
        assertEquals(202, available)
        val button = 72
        val padding = 2 * 8
        val singleRow = frameBudget(available, footer = button + padding, target = 48)
        assertEquals(114, singleRow.bodyHeight)
        assertFalse(singleRow.scrollTogether)
        val wrapped = frameBudget(available, footer = button * 2 + 4 + padding, target = 48)
        assertEquals(38, wrapped.bodyHeight)
        assertTrue(wrapped.scrollTogether)
    }

    @Test
    fun vaultPasswordFocusFollowsValidationAndStopClearsEveryField() {
        val valid = "🔑".repeat(MIN_PASSWORD_CHARS)
        val short = "🔑".repeat(MIN_PASSWORD_CHARS - 1)
        assertEquals(VaultPasswordInput.Current, firstInvalidVaultPassword("", short, ""))
        assertEquals(VaultPasswordInput.New, firstInvalidVaultPassword("x", short, short))
        assertEquals(VaultPasswordInput.Repeat, firstInvalidVaultPassword("x", valid, short))
        assertNull(firstInvalidVaultPassword("x", valid, valid))
        val fields = arrayOf(mutableStateOf("x"), mutableStateOf(valid), mutableStateOf(valid))
        clearStoppedVaultInputs(Lifecycle.Event.ON_PAUSE, fields)
        assertEquals(listOf("x", valid, valid), fields.map { it.value })
        clearStoppedVaultInputs(Lifecycle.Event.ON_STOP, fields)
        assertTrue(fields.all { it.value.isEmpty() })
        val unlock = arrayOf(mutableStateOf(valid))
        clearStoppedVaultInputs(Lifecycle.Event.ON_STOP, unlock)
        assertEquals("", unlock.single().value)
    }
}
