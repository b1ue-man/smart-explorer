package app.smartexplorer.android.update

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import app.smartexplorer.android.BuildConfig
import app.smartexplorer.android.api.FilesApi
import app.smartexplorer.android.api.UpdateApi
import app.smartexplorer.android.api.UpdateDownload
import app.smartexplorer.android.api.UpdateInfo
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.prefs.AppPrefs
import app.smartexplorer.android.system.Permissions
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext

/**
 * Update checks against the feed (`update.check`), the APK download (`update.download`, SHA-256
 * checked by the core) and the install through a `PackageInstaller` session ([UpdateInstaller]).
 *
 * Automatic updates (plan 2026-12-03, E5): while `AppPrefs.autoUpdateCheck` is on, the hourly
 * [UpdateWorker] and the UI start (at most once per day) run [UpdatePolicy.autoAction]: check,
 * download a newer version and install it without a click wherever Android allows it. With the
 * setting off nothing is checked or installed automatically; the card's buttons still work.
 */
object UpdateChecker {
    private const val TAG = "SmartExplorerUpdate"
    private const val CHECK_INTERVAL_MS = 24L * 60 * 60 * 1000

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val stateFlow = MutableStateFlow<UpdateState>(UpdateState.Idle)
    private val busy = AtomicBoolean(false)
    private val autoRun = Mutex()

    /** System confirmation of the pending session (`Intent.EXTRA_INTENT` of STATUS_PENDING_USER_ACTION). */
    @Volatile private var pendingConfirmation: Intent? = null

    /** Versions already announced in this process, so an hourly retry does not repeat the notification. */
    @Volatile private var announcedVersion: String? = null
    @Volatile private var permissionNotifiedFor: String? = null

    val state: StateFlow<UpdateState> = stateFlow.asStateFlow()

    /**
     * UI start: shows an APK kept from an earlier process and, while the setting is on, runs the
     * automatic update at most once per day here (the hourly worker carries the rest).
     */
    fun maybeCheck(context: Context) {
        val app = context.applicationContext
        val now = System.currentTimeMillis()
        val last = AppPrefs.lastUpdateCheckMs.value
        // A clock set back (now < last) counts as due.
        val due = !(now >= last && now - last < CHECK_INTERVAL_MS)
        scope.launch {
            restoreReady(app)
            if (AppPrefs.autoUpdateCheck.value && due) runAutomatic(app)
        }
    }

    /** The automatic run of the periodic worker; the job outlives a stopped worker. */
    internal fun launchAutomatic(context: Context): Job {
        val app = context.applicationContext
        return scope.launch { runAutomatic(app) }
    }

    /** [Jetzt prüfen]; ignored while a check or download runs or an APK is ready. */
    fun checkNow(context: Context) {
        val app = context.applicationContext
        scope.launch { check(app, automatic = false) }
    }

    /** [Installieren] on an available version: download, then install. */
    fun download(context: Context) {
        val info = when (val current = stateFlow.value) {
            is UpdateState.Available -> current.info
            is UpdateState.Failed -> current.info ?: return
            else -> return
        }
        val app = context.applicationContext
        scope.launch { downloadAndInstall(app, info, userInitiated = true) }
    }

    fun cancelDownload() {
        val taskId = (stateFlow.value as? UpdateState.Downloading)?.taskId ?: return
        scope.launch {
            try {
                FilesApi.cancelTask(taskId)
            } catch (e: CoreException) {
                Log.w(TAG, "update download not canceled: ${e.kind}: ${e.message}")
            }
        }
    }

    /**
     * [Installieren] on a ready APK (main thread): starts a pending system confirmation from the
     * activity, otherwise installs through a new session that commits at once.
     */
    internal fun install(context: Context): UpdateInstaller.Outcome? {
        val ready = stateFlow.value as? UpdateState.Ready ?: return null
        val confirm = pendingConfirmation
        if (ready.needsConfirmation && confirm != null && context is Activity) {
            try {
                context.startActivity(confirm)
                return UpdateInstaller.Outcome.Started
            } catch (e: ActivityNotFoundException) {
                pendingConfirmation = null
            }
        }
        if (ready.installing) return UpdateInstaller.Outcome.Started
        val app = context.applicationContext
        if (!Permissions.canInstallPackages(app)) {
            stateFlow.value = ready.copy(needsPermission = true)
            return UpdateInstaller.Outcome.NeedsPermission
        }
        if (UpdateInstaller.apkFile(app, ready.path) == null) {
            UpdateStore.clearReadyApk(app)
            stateFlow.value = UpdateState.Failed("Update-Datei nicht gefunden – bitte erneut laden.", ready.info)
            return UpdateInstaller.Outcome.InvalidFile
        }
        scope.launch { installReady(app, userInitiated = true) }
        return UpdateInstaller.Outcome.Started
    }

    /** STATUS_SUCCESS (a self-update usually ends the process before this arrives). */
    internal fun onInstalled(context: Context) {
        val version = (stateFlow.value as? UpdateState.Ready)?.info?.latest ?: BuildConfig.VERSION_NAME
        Log.i(TAG, "update $version installed")
        pendingConfirmation = null
        UpdateStore.clearAll(context)
        UpdateNotices.cancel(context)
        stateFlow.value = UpdateState.UpToDate(version)
    }

    /** STATUS_PENDING_USER_ACTION: API 30, missing permission, or Android asks anyway. */
    internal fun onNeedsConfirmation(context: Context, confirm: Intent) {
        Log.i(TAG, "update install waits for the user's confirmation")
        pendingConfirmation = confirm
        val ready = stateFlow.value as? UpdateState.Ready
        if (ready != null) stateFlow.value = ready.copy(installing = false, needsConfirmation = true, error = null)
        UpdateNotices.confirm(context, confirm, ready?.info?.latest ?: UpdateStore.readyApk(context)?.version)
    }

    /** A failed install keeps the APK; the next automatic run (or the button) tries again. */
    internal fun onInstallFailed(context: Context, message: String) {
        Log.w(TAG, "update install failed: $message")
        pendingConfirmation = null
        UpdateStore.clearCommittedSession(context)
        val ready = stateFlow.value as? UpdateState.Ready ?: return
        stateFlow.value = ready.copy(installing = false, needsConfirmation = false, error = message)
    }

    /** MY_PACKAGE_REPLACED: whatever was pending belongs to the replaced version. */
    internal fun onPackageReplaced(context: Context) {
        pendingConfirmation = null
        UpdateStore.clearAll(context)
        UpdateNotices.cancel(context)
    }

    private suspend fun runAutomatic(app: Context) {
        if (!autoRun.tryLock()) return
        try {
            if (!AppPrefs.autoUpdateCheck.value) return
            restoreReady(app)
            val waiting = sessionWaiting(app)
            var checked = false
            while (true) {
                when (UpdatePolicy.autoAction(AppPrefs.autoUpdateCheck.value, stateFlow.value, checked, waiting)) {
                    UpdatePolicy.AutoAction.Nothing -> return
                    UpdatePolicy.AutoAction.Check -> {
                        check(app, automatic = true)
                        checked = true
                    }
                    UpdatePolicy.AutoAction.Download -> {
                        val info = when (val current = stateFlow.value) {
                            is UpdateState.Available -> current.info
                            is UpdateState.Failed -> current.info
                            else -> null
                        } ?: return
                        downloadAndInstall(app, info, userInitiated = false)
                        return
                    }
                    UpdatePolicy.AutoAction.Install -> {
                        installReady(app, userInitiated = false)
                        return
                    }
                }
            }
        } finally {
            autoRun.unlock()
        }
    }

    /** A fresh process shows (and may install) the verified APK an earlier process left ready. */
    private fun restoreReady(app: Context) {
        if (stateFlow.value != UpdateState.Idle) return
        val stored = UpdateStore.readyApk(app) ?: return
        if (stored.version == BuildConfig.VERSION_NAME || UpdateInstaller.apkFile(app, stored.path) == null) {
            UpdateStore.clearReadyApk(app)
            return
        }
        val info = UpdateInfo(current = BuildConfig.VERSION_NAME, latest = stored.version, available = true)
        stateFlow.compareAndSet(UpdateState.Idle, UpdateState.Ready(info, stored.path, needsPermission = false))
    }

    /** Whether the session committed last still waits (gentle constraints or the user's confirmation). */
    private fun sessionWaiting(app: Context): Boolean {
        val session = UpdateStore.committedSession(app) ?: return false
        val waiting = UpdatePolicy.sessionWaiting(
            System.currentTimeMillis(),
            session.committedAtMs,
            UpdateInstaller.sessionAlive(app, session.id),
        )
        if (!waiting) UpdateStore.clearCommittedSession(app)
        return waiting
    }

    private suspend fun check(context: Context, automatic: Boolean) {
        val previous = stateFlow.value
        if (previous is UpdateState.Downloading || previous is UpdateState.Ready) return
        if (!busy.compareAndSet(false, true)) return
        try {
            if (!automatic) stateFlow.value = UpdateState.Checking
            val info = UpdateApi.check()
            AppPrefs.setLastUpdateCheckMs(System.currentTimeMillis())
            stateFlow.value = if (info.available) UpdateState.Available(info) else UpdateState.UpToDate(info.current)
        } catch (e: CoreException) {
            if (automatic) {
                // Offline is normal: stay quiet and try again at the next run.
                Log.w(TAG, "automatic update check failed: ${e.kind}: ${e.message}")
                stateFlow.value = previous
            } else {
                stateFlow.value = UpdateState.Failed("Prüfung fehlgeschlagen: ${e.message ?: e.kind}", null)
            }
        } finally {
            busy.set(false)
        }
    }

    private suspend fun downloadAndInstall(app: Context, info: UpdateInfo, userInitiated: Boolean) {
        if (!busy.compareAndSet(false, true)) return
        UpdateNotices.cancel(app)
        stateFlow.value = UpdateState.Downloading(info, null)
        try {
            stateFlow.value = downloadVerified(info)
        } finally {
            busy.set(false)
        }
        when (val now = stateFlow.value) {
            is UpdateState.Ready -> {
                UpdateStore.setReadyApk(app, now.info.latest, now.path)
                installReady(app, userInitiated)
            }
            is UpdateState.Failed -> if (!userInitiated && announcedVersion != info.latest) {
                // The automatic download failed: point the user to the card, once per version.
                announcedVersion = info.latest
                UpdateNotices.available(app, info.latest)
            }
            else -> Unit
        }
    }

    /**
     * Installs the ready APK through a session per [UpdatePolicy.installPlan]. Without
     * "Unbekannte Apps installieren" the automatic run posts a notification to that setting.
     */
    private suspend fun installReady(app: Context, userInitiated: Boolean): UpdateInstaller.Outcome? {
        val ready = stateFlow.value as? UpdateState.Ready ?: return null
        if (ready.installing) return UpdateInstaller.Outcome.Started
        val plan = UpdatePolicy.installPlan(Build.VERSION.SDK_INT, Permissions.canInstallPackages(app), userInitiated)
        return when (plan) {
            UpdatePolicy.InstallPlan.NeedsPermission -> {
                stateFlow.value = ready.copy(needsPermission = true)
                if (!userInitiated && permissionNotifiedFor != ready.info.latest) {
                    permissionNotifiedFor = ready.info.latest
                    UpdateNotices.needsPermission(app, ready.info.latest)
                }
                UpdateInstaller.Outcome.NeedsPermission
            }
            is UpdatePolicy.InstallPlan.Session -> {
                val file = UpdateInstaller.apkFile(app, ready.path)
                if (file == null) {
                    UpdateStore.clearReadyApk(app)
                    stateFlow.value = UpdateState.Failed("Update-Datei nicht gefunden – bitte erneut laden.", ready.info)
                    return UpdateInstaller.Outcome.InvalidFile
                }
                pendingConfirmation = null
                UpdateNotices.cancel(app)
                stateFlow.value = ready.copy(needsPermission = false, installing = true, needsConfirmation = false, error = null)
                try {
                    val sessionId = withContext(Dispatchers.IO) { UpdateInstaller.commit(app, file, plan) }
                    UpdateStore.setCommittedSession(app, sessionId, System.currentTimeMillis())
                    Log.i(TAG, "update ${ready.info.latest} committed (session $sessionId, gentle=${plan.gentle})")
                } catch (e: UpdateInstaller.InstallException) {
                    Log.w(TAG, "update ${ready.info.latest} not committed", e)
                    stateFlow.value = ready.copy(needsPermission = false, error = e.message)
                }
                UpdateInstaller.Outcome.Started
            }
        }
    }

    private suspend fun downloadVerified(info: UpdateInfo): UpdateState = try {
        val taskId = UpdateApi.download()
        stateFlow.value = UpdateState.Downloading(info, taskId)
        val task = FilesApi.awaitTask(taskId)
        when (task.state) {
            "done" -> {
                val result = FilesApi.resultOf(task, UpdateDownload.serializer())
                    ?: throw CoreException("internal", "Download ohne Ergebnis")
                UpdateState.Ready(info.copy(latest = result.version.ifBlank { info.latest }), result.path, needsPermission = false)
            }
            "canceled" -> UpdateState.Available(info)
            // A wrong checksum ends the task with the core's message ("Download beschädigt – nicht installiert").
            else -> UpdateState.Failed(task.message?.takeIf { it.isNotBlank() } ?: "Download fehlgeschlagen", info)
        }
    } catch (e: CoreException) {
        UpdateState.Failed("Download fehlgeschlagen: ${e.message ?: e.kind}", info)
    }
}
