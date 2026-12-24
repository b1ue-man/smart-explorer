package app.smartexplorer.android.ui.share

import app.smartexplorer.android.ui.AppNav
import app.smartexplorer.android.ui.MainTab
import app.smartexplorer.android.ui.NavRequest
import app.smartexplorer.android.ui.common.AdaptiveWidth
import app.smartexplorer.android.ui.common.adaptiveWidth
import app.smartexplorer.android.ui.common.isLowHeight
import app.smartexplorer.android.ui.common.remainingBottom
import app.smartexplorer.android.ui.navigationPlan
import app.smartexplorer.android.ui.navigationSpan
import app.smartexplorer.android.ui.settings.CONNECTIONS_SUMMARY
import app.smartexplorer.android.ui.settings.LanguagePackImport
import app.smartexplorer.android.ui.settings.SettingsArea
import app.smartexplorer.android.ui.settings.SettingsDelivery
import app.smartexplorer.android.ui.settings.SettingsDestination
import app.smartexplorer.android.ui.settings.SettingsDetail
import app.smartexplorer.android.ui.settings.deviceSettingsAreaFor
import app.smartexplorer.android.ui.settings.settingsFocusFor
import app.smartexplorer.android.ui.vaults.vaultBack
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class GAnd3AppFrameShareTest {
    @Test
    fun frameBudgetsLabelsSplitFoldAndInsets() {
        val slots = listOf(64f, 64f, 96f, 64f)
        fun plan(width: Int, height: Int, safe: Float = width.toFloat(), files: Boolean = true) =
            navigationPlan(adaptiveWidth(width), isLowHeight(height), safe, slots, files)
        assertFalse(plan(599, 320).rail)
        assertFalse(plan(600, 480).rail)
        assertTrue(plan(600, 479, 416f).rail)
        assertFalse(plan(839, 412, 415f).rail)
        assertTrue(plan(840, 480, 737f).rail)
        assertFalse(plan(840, 480, 736f).rail)
        assertTrue(plan(840, 480, 736f, files = false).rail)
        assertFalse(plan(320, 640).scrollBar)
        assertTrue(plan(320, 640, 280f).scrollBar)
        val large = listOf(88f, 68f, 208f, 70f)
        assertTrue(navigationPlan(AdaptiveWidth.Compact, false, 360f, large, true).scrollBar)
        assertFalse(navigationPlan(AdaptiveWidth.Expanded, false, 840f, large, true).rail)
        assertTrue(navigationPlan(AdaptiveWidth.Expanded, false, 915f, large, true).rail)
        assertFalse(navigationPlan(AdaptiveWidth.Expanded, false, 915f, slots, true, startSide = 415f).rail)
        val span = navigationSpan(915f, 415f, 480f)
        assertEquals(435f, span.start, 0f)
        assertEquals(480f, span.size, 0f)
        assertEquals(0, remainingBottom(48, 0, 48 + 72))
        assertEquals(140, remainingBottom(48, 260, 48 + 72))
    }

    @Test
    fun backClosesOnlyDeepestOwnerAndReturnsToCaller() {
        val appearance = SettingsDestination(SettingsArea.Appearance)
        assertEquals(appearance, appearance.copy(detail = SettingsDetail.Languages).back())
        val diagnostics = SettingsDestination(SettingsArea.Diagnostics)
        for (detail in listOf(SettingsDetail.About, SettingsDetail.ErrorLog)) {
            assertEquals(diagnostics, diagnostics.copy(detail = detail).back())
        }
        for (fromSettings in listOf(true, false)) {
            val trail = mutableListOf<String>()
            var merge = true
            var detail = true
            var comparison = true
            repeat(4) {
                val host = vaultBack(comparison, { comparison = false; trail.add("Liste") }) {
                    val destination = SettingsDestination(SettingsArea.Vaults).back()
                    trail.add(if (fromSettings) destination.area.label else "Mehr")
                }
                val closeDetail = vaultBack(detail, { detail = false; trail.add("Vergleich") }, host)
                val back = vaultBack(merge, { merge = false; trail.add("Detail") }, closeDetail)
                back()
            }
            assertEquals(listOf("Detail", "Vergleich", "Liste", if (fromSettings) "Dieses Gerät" else "Mehr"), trail)
        }
    }

    @Test
    fun requestBadgeRequiresCurrentUncoveredVisibleBlock() {
        assertTrue(isOpenRequest(true, false))
        assertTrue(isOpenRequest(false, true))
        assertFalse(isOpenRequest(false, false))
        val initial = RequestVisibility()
        val reported = initial.report(2).report(2)
        assertEquals(2, reported.unseenCount)
        assertEquals("2 neue Anfragen", requestBadgeLabel(reported.unseenCount))
        assertSame(reported, reported.reconcile(initial.revision, emptySet()))
        assertSame(reported, reported.shown(reported.itemKey, true))
        val current = reported.reconcile(reported.revision, setOf("A", "B"))
        assertSame(current, current.shown(reported.itemKey, true))
        fun seen(active: Boolean = true, covered: Boolean = false, moving: Boolean = false, y: Int = 100) =
            current.shown(current.itemKey, requestInView(active, covered, moving, y, 300, 0, 200, 48))
        assertEquals(2, seen(active = false).unseenCount)
        assertEquals(2, seen(covered = true).unseenCount)
        assertEquals(2, seen(moving = true).unseenCount)
        assertEquals(2, seen(y = 250).unseenCount)
        assertEquals(2, seen(y = 195).unseenCount)
        val visible = seen()
        assertEquals(0, visible.unseenCount)
        assertEquals(2, visible.openCount)
        val next = visible.report(2)
        val changed = next.reconcile(next.revision, setOf("B", "C"))
        assertEquals("1 neue Anfrage", requestBadgeLabel(changed.unseenCount))
        val empty = changed.reconcile(changed.revision, emptySet())
        assertEquals(0, empty.openCount)
        assertEquals(1, empty.reconcile(empty.revision, setOf("B")).unseenCount)
        assertEquals(MainTab.Share, AppNav.tabFor(NavRequest.ShowShareRequests))
        assertEquals(SettingsArea.Devices, deviceSettingsAreaFor(NavRequest.ShowShareRequests))
    }

    @Test
    fun accessRefreshRecoversReadWithoutClearingActionError() {
        val empty = AccessFacts()
        val initial = AccessState()
        assertTrue(initial.firstLoad)
        assertFalse(initial.read(empty).visible)
        assertTrue(initial.read(AccessFacts(reconfirm = 1)).visible)
        assertTrue(initial.read(AccessFacts(workerError = "Dienst")).visible)
        assertTrue(initial.read(AccessFacts(sharesFolders = true, storageAccess = false)).visible)
        assertTrue(initial.read(AccessFacts(notices = listOf(AccessNotice("outgoing", "A")))).visible)
        assertFalse(initial.read(AccessFacts(gaps = listOf(AccessGap("rights_pending", "A")))).visible)
        assertTrue(initial.read(AccessFacts(gaps = listOf(AccessGap("not_shared", "A")))).visible)
        var state = initial
        var now = 0L
        val reads = mutableListOf<Long>()
        runBlocking {
            val stop = CancellationException("stop")
            try {
                pollAccess(wait = { interval ->
                    if (reads.size == 2) throw stop
                    now += interval
                }) {
                    reads.add(now)
                    if (reads.size == 1) {
                        state = state.failed("Lesen")
                        assertTrue(state.visible)
                        assertNull(state.facts)
                        assertEquals("Lesen", state.readError)
                    } else {
                        state = state.copy(actionError = "Schreiben").read(empty)
                    }
                }
            } catch (cancel: CancellationException) {
                assertSame(stop, cancel)
            }
        }
        assertEquals(listOf(0L, 15_000L), reads)
        assertTrue(state.visible)
        assertNull(state.readError)
        assertEquals("Schreiben", state.actionError)
        val failure = state.failed("Verbindung")
        assertTrue(failure.stale)
        assertSame(empty, failure.facts)
        val retry = failure.retry()
        assertEquals(failure.reloads + 1, retry.reloads)
        assertTrue(retry.loading)
        assertFalse(retry.read(empty).stale)
        assertEquals("Schreiben", retry.read(empty).actionError)
    }

    @Test
    fun repeatedSettingsDeliveriesReplaceDetailAndKeepImportAlive() {
        val targets = mapOf(
            NavRequest.ShowUpdate to SettingsArea.Updates,
            NavRequest.ShowBackgroundSettings to SettingsArea.Background,
            NavRequest.ShowLauncherSettings to SettingsArea.Integration,
        )
        runBlocking {
            val finish = CompletableDeferred<Boolean>()
            val imports = LanguagePackImport(this)
            imports.start { finish.await() }
            kotlinx.coroutines.yield() // the import is already suspended before the first delivery
            for ((request, area) in targets) {
                var destination = SettingsDestination(SettingsArea.Appearance, SettingsDetail.Languages)
                assertTrue(destination.languagesOpen)
                val first = SettingsDelivery(requireNotNull(settingsFocusFor(request)), 1L)
                val repeated = first.copy(revision = 2L)
                for (delivery in listOf(first, repeated)) {
                    destination = SettingsDestination.forFocus(delivery.focus)
                    assertEquals(area, destination.area)
                    assertNull(destination.detail)
                    assertFalse(destination.languagesOpen)
                    assertTrue(imports.status.value.busy)
                }
                assertSame(repeated, repeated.afterHandled(first))
                assertNull(repeated.afterHandled(repeated))
            }
            finish.complete(true)
            kotlinx.coroutines.yield()
            assertFalse(imports.status.value.busy)
            assertEquals(1L, imports.status.value.revision)
        }
    }

    @Test
    fun screenLoadsRejectStaleResponsesAndPreserveHostRules() {
        val loading = ScreenDeviceLoad<String>().start()
        val failure = loading.failed(loading.generation, "Netz")
        assertNull(failure.devices)
        assertFalse(failure.stale)
        val retry = failure.start()
        val empty = retry.read(retry.generation, emptyList())
        assertEquals(emptyList<String>(), empty.devices)
        assertNull(empty.failure)
        val next = empty.start()
        val success = next.read(next.generation, listOf("A"))
        val refresh = success.start()
        val stale = refresh.failed(refresh.generation, "Netz")
        assertTrue(stale.stale)
        assertEquals(listOf("A"), stale.devices)
        val newest = stale.start()
        assertSame(newest, newest.read(refresh.generation, listOf("B")))
        assertSame(newest, newest.failed(refresh.generation, "alt"))
        assertEquals(listOf("C"), newest.read(newest.generation, listOf("C")).devices)
        val room = ScreenAddress("room", "R", "A")
        assertTrue(room.matches("room", "R", "A"))
        assertFalse(room.matches("room", "R", "B"))
        assertFalse(room.matches("direct", "R", "A"))
        assertFalse(room.matches("room", "S", "A"))
        assertTrue(ScreenAddress("direct", "D", null).matches("direct", "D", "A"))
        assertFalse(offersScreenControl("off"))
        assertTrue(offersScreenControl("unknown"))
        assertTrue(offersScreenControl(null))
    }

    @Test
    fun germanDeviceLabelsKeepCodeAndIntentTokensIntact() {
        assertEquals("Kein Share-Server – nur LAN (Einstellungen → Dieses Gerät → Share-Server)", shareServerLabel(null))
        assertEquals("Share-Server: test:42", shareServerLabel("test:42"))
        assertEquals("SFTP, FTP/FTPS, SMB, WebDAV und Google Drive verwalten", CONNECTIONS_SUMMARY)
        assertEquals("Direkt-Code kopieren", DirectCodeText.COPY)
        assertEquals("Direkt-Code hinzufügen", DirectCodeText.ADD)
        assertEquals("Direkt-Code erneuern?", DirectCodeText.RENEW)
        assertEquals("Direkt-Code des Zielgeräts", DirectCodeText.TARGET)
        val code = " Direct-Aé+/=\n"
        var copied = ""
        DirectCodeText.copy(code) { label, payload ->
            assertEquals("Direkt-Code", label)
            copied = payload
        }
        assertArrayEquals(code.toByteArray(), copied.toByteArray())
        for ((token, value) in listOf(
            "selectTab" to "Share", "showShareRequests" to null, "showUpdate" to null,
            "showLauncherSettings" to null, "showBackgroundSettings" to null,
        )) {
            val request = requireNotNull(AppNav.decode(token, value))
            assertEquals(token to value, AppNav.encode(request))
        }
    }
}
