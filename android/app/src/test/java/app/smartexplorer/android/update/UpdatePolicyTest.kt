package app.smartexplorer.android.update

import android.content.pm.PackageInstaller
import app.smartexplorer.android.api.UpdateInfo
import app.smartexplorer.android.update.UpdatePolicy.AutoAction
import app.smartexplorer.android.update.UpdatePolicy.InstallPlan
import app.smartexplorer.android.update.UpdatePolicy.StatusAction
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Plan 2026-12-03 (docs/plaene/2026-12-03-automatische-updates), E5: decisions of the automatic Android update. */
class UpdatePolicyTest {
    private val info = UpdateInfo(current = "0.5.216", latest = "0.5.217", available = true)
    private val ready = UpdateState.Ready(info, "/data/user/0/app/cache/update/se.apk", needsPermission = false)

    private val allStates: List<UpdateState> = listOf(
        UpdateState.Idle,
        UpdateState.Checking,
        UpdateState.UpToDate("0.5.216"),
        UpdateState.Available(info),
        UpdateState.Downloading(info, "t1"),
        ready,
        ready.copy(needsConfirmation = true),
        ready.copy(installing = true),
        UpdateState.Failed("offline", null),
        UpdateState.Failed("Download beschädigt", info),
    )

    @Test
    fun updateAutoTaskInstallPathPerApiLevelAndPermission() {
        // Without "Unbekannte Apps installieren": always the way to the system setting.
        for (sdk in 30..36) {
            assertEquals(InstallPlan.NeedsPermission, UpdatePolicy.installPlan(sdk, canInstallPackages = false, userInitiated = false))
            assertEquals(InstallPlan.NeedsPermission, UpdatePolicy.installPlan(sdk, canInstallPackages = false, userInitiated = true))
        }
        // API 30: a session, but Android asks the user (no setRequireUserAction yet).
        assertEquals(InstallPlan.Session(noUserAction = false, gentle = false, gentleTimeoutMs = 0), UpdatePolicy.installPlan(30, true, false))
        // API 31-33: without user action, committed at once.
        for (sdk in 31..33) {
            assertEquals(InstallPlan.Session(noUserAction = true, gentle = false, gentleTimeoutMs = 0), UpdatePolicy.installPlan(sdk, true, false))
        }
        // API 34+: the automatic install waits gently, with a bounded timeout.
        for (sdk in 34..36) {
            val plan = UpdatePolicy.installPlan(sdk, true, userInitiated = false) as InstallPlan.Session
            assertTrue(plan.noUserAction)
            assertTrue(plan.gentle)
            assertEquals(UpdatePolicy.GENTLE_TIMEOUT_MS, plan.gentleTimeoutMs)
            assertTrue(plan.gentleTimeoutMs > 0)
            // The "Installieren" button commits at once.
            assertEquals(InstallPlan.Session(noUserAction = true, gentle = false, gentleTimeoutMs = 0), UpdatePolicy.installPlan(sdk, true, userInitiated = true))
        }
    }

    @Test
    fun updateAutoTaskWorkerDecisionTable() {
        // Setting off: nothing in any state, checked or not, session or not.
        for (state in allStates) for (checked in listOf(false, true)) for (waiting in listOf(false, true)) {
            assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(false, state, checked, waiting))
        }
        // A committed session still waits: nothing, whatever the state.
        for (state in allStates) assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(true, state, false, true))
        // Nothing known yet: ask the feed once, then stop.
        assertEquals(AutoAction.Check, UpdatePolicy.autoAction(true, UpdateState.Idle, false, false))
        assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(true, UpdateState.Idle, true, false))
        assertEquals(AutoAction.Check, UpdatePolicy.autoAction(true, UpdateState.Failed("offline", null), false, false))
        assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(true, UpdateState.Failed("offline", null), true, false))
        // Up to date: checked again next hour, nothing after the check.
        assertEquals(AutoAction.Check, UpdatePolicy.autoAction(true, UpdateState.UpToDate("0.5.216"), false, false))
        assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(true, UpdateState.UpToDate("0.5.216"), true, false))
        // Newer version: download (then install); a failed download is retried.
        assertEquals(AutoAction.Download, UpdatePolicy.autoAction(true, UpdateState.Available(info), true, false))
        assertEquals(AutoAction.Download, UpdatePolicy.autoAction(true, UpdateState.Failed("Download beschädigt", info), false, false))
        // Ready APK present: install without a new download, also after a failed install or a pending confirmation.
        assertEquals(AutoAction.Install, UpdatePolicy.autoAction(true, ready, false, false))
        assertEquals(AutoAction.Install, UpdatePolicy.autoAction(true, ready.copy(error = "Installation fehlgeschlagen"), false, false))
        assertEquals(AutoAction.Install, UpdatePolicy.autoAction(true, ready.copy(needsConfirmation = true), false, false))
        assertEquals(AutoAction.Install, UpdatePolicy.autoAction(true, ready.copy(needsPermission = true), false, false))
        // Work in progress: nothing.
        assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(true, UpdateState.Checking, false, false))
        assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(true, UpdateState.Downloading(info, null), false, false))
        assertEquals(AutoAction.Nothing, UpdatePolicy.autoAction(true, ready.copy(installing = true), false, false))
    }

    @Test
    fun updateAutoTaskCommittedSessionWaitsOnlyWithinTheGentleWindow() {
        val committed = 1_000_000L
        val window = UpdatePolicy.GENTLE_TIMEOUT_MS + UpdatePolicy.SESSION_GRACE_MS
        assertTrue(UpdatePolicy.sessionWaiting(committed, committed, sessionAlive = true))
        assertTrue(UpdatePolicy.sessionWaiting(committed + window - 1, committed, sessionAlive = true))
        assertFalse(UpdatePolicy.sessionWaiting(committed + window, committed, sessionAlive = true))
        // Gone (installed, failed, abandoned) or never recorded.
        assertFalse(UpdatePolicy.sessionWaiting(committed + 1, committed, sessionAlive = false))
        assertFalse(UpdatePolicy.sessionWaiting(committed, 0, sessionAlive = true))
        // Clock set back: a new session may replace it.
        assertFalse(UpdatePolicy.sessionWaiting(committed - 1, committed, sessionAlive = true))
    }

    @Test
    fun updateAutoTaskInstallStatusHandling() {
        assertEquals(StatusAction.Installed, UpdatePolicy.statusAction(PackageInstaller.STATUS_SUCCESS))
        assertEquals(StatusAction.AskUser, UpdatePolicy.statusAction(PackageInstaller.STATUS_PENDING_USER_ACTION))
        assertEquals(StatusAction.CommitNow, UpdatePolicy.statusAction(PackageInstaller.STATUS_FAILURE_TIMEOUT))
        for (status in listOf(
            PackageInstaller.STATUS_FAILURE,
            PackageInstaller.STATUS_FAILURE_ABORTED,
            PackageInstaller.STATUS_FAILURE_BLOCKED,
            PackageInstaller.STATUS_FAILURE_CONFLICT,
            PackageInstaller.STATUS_FAILURE_INCOMPATIBLE,
            PackageInstaller.STATUS_FAILURE_INVALID,
            PackageInstaller.STATUS_FAILURE_STORAGE,
        )) {
            assertEquals(StatusAction.Failed, UpdatePolicy.statusAction(status))
        }
        // The documented constant values the policy relies on.
        assertEquals(0, PackageInstaller.STATUS_SUCCESS)
        assertEquals(-1, PackageInstaller.STATUS_PENDING_USER_ACTION)
        assertEquals(8, PackageInstaller.STATUS_FAILURE_TIMEOUT)
    }

    @Test
    fun reviewR24008SemverDowngradeAndStatusCacheEviction() {
        assertTrue(UpdatePolicy.isNewerSemver("0.5.232", "0.5.231"))
        assertTrue(UpdatePolicy.isNewerSemver("v0.6.0", "0.5.999"))
        assertFalse(UpdatePolicy.isNewerSemver("0.5.231", "0.5.231"))
        assertFalse(UpdatePolicy.isNewerSemver("0.5.230", "0.5.231"))
        assertFalse(UpdatePolicy.isNewerSemver("0.5.232-rc.1", "0.5.232"))
        assertTrue(UpdatePolicy.isNewerSemver("0.5.232", "0.5.232-rc.1"))
        assertFalse(UpdatePolicy.isNewerSemver("not-a-version", "0.5.231"))

        assertTrue(UpdatePolicy.isValidSha256Hex("a".repeat(64)))
        assertTrue(UpdatePolicy.isValidSha256Hex("0123456789abcdefABCDEF".padEnd(64, '0')))
        assertFalse(UpdatePolicy.isValidSha256Hex(""))
        assertFalse(UpdatePolicy.isValidSha256Hex("a".repeat(63)))
        assertFalse(UpdatePolicy.isValidSha256Hex("g".repeat(64)))

        assertFalse(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_SUCCESS))
        assertFalse(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_PENDING_USER_ACTION))
        assertFalse(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_FAILURE_TIMEOUT))
        assertFalse(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_FAILURE_ABORTED))
        assertTrue(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_FAILURE))
        assertTrue(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_FAILURE_INVALID))
        assertTrue(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_FAILURE_CONFLICT))
        assertTrue(UpdatePolicy.shouldEvictCachedApkOnStatus(PackageInstaller.STATUS_FAILURE_INCOMPATIBLE))
    }

    @Test
    fun reviewR24008CopyAndVerifySha256RejectsTamperedOrTruncatedApk() {
        val payload = "smart-explorer-apk-payload-v0.5.232".encodeToByteArray()
        val expectedSha = java.security.MessageDigest.getInstance("SHA-256")
            .digest(payload)
            .joinToString("") { "%02x".format(it.toInt() and 0xff) }

        val outOk = java.io.ByteArrayOutputStream()
        UpdateInstaller.copyAndVerifySha256(
            payload.inputStream(),
            outOk,
            payload.size.toLong(),
            expectedSha,
        )
        assertTrue(payload.contentEquals(outOk.toByteArray()))

        // Tampered digest throws CorruptApkException before commit.
        val wrongSha = "0".repeat(64)
        var threwWrongSha = false
        try {
            UpdateInstaller.copyAndVerifySha256(
                payload.inputStream(),
                java.io.ByteArrayOutputStream(),
                payload.size.toLong(),
                wrongSha,
            )
        } catch (_: UpdateInstaller.CorruptApkException) {
            threwWrongSha = true
        }
        assertTrue(threwWrongSha)

        // Missing digest or truncated length throws CorruptApkException.
        var threwMissingSha = false
        try {
            UpdateInstaller.copyAndVerifySha256(
                payload.inputStream(),
                java.io.ByteArrayOutputStream(),
                payload.size.toLong(),
                "",
            )
        } catch (_: UpdateInstaller.CorruptApkException) {
            threwMissingSha = true
        }
        assertTrue(threwMissingSha)

        var threwTruncated = false
        try {
            UpdateInstaller.copyAndVerifySha256(
                payload.inputStream(),
                java.io.ByteArrayOutputStream(),
                (payload.size + 4).toLong(),
                expectedSha,
            )
        } catch (_: UpdateInstaller.CorruptApkException) {
            threwTruncated = true
        }
        assertTrue(threwTruncated)
    }
}
