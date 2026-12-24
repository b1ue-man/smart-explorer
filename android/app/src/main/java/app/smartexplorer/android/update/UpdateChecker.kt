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
 * checked by the core and persisted in [UpdateStore]) and the install through a `PackageInstaller`
 * session ([UpdateInstaller]) with SHA-256 revalidation immediately before commit.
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
            } catch (_: ActivityNotFoundException) {
                pendingConfirmation = null
            }
        }
        if (ready.installing) return UpdateInstaller.Outcome.Started
        val app = context.applicationContext
        if (!Permissions.canInstallPackages(app)) {
            stateFlow.value = ready.copy(needsPermission = true)
            return UpdateInstaller.Outcome.NeedsPermission
        }
        if (
            UpdateInstaller.apkFile(app, ready.path) == null ||
            !UpdatePolicy.isValidSha256Hex(ready.sha256) ||
            !UpdatePolicy.isNewerSemver(ready.info.latest, BuildConfig.VERSION_NAME)
        ) {
            UpdateInstaller.deleteCachedApk(app, ready.path)
            UpdateStore.clearReadyApk(app)
            stateFlow.value = UpdateState.Failed("Update-Datei ungültig oder veraltet – bitte erneut laden.", ready.info)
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

    /**
     * Handles an install failure. User aborts (`evictCache = false`) keep the verified ready APK;
     * real installer errors (`evictCache = true`) delete the cached APK and clear [UpdateStore] so
     * corrupt or downgraded cache files do not loop hourly.
     */
    internal fun onInstallFailed(context: Context, message: String, evictCache: Boolean = true) {
        Log.w(TAG, "update install failed (evictCache=$evictCache): $message")
        pendingConfirmation = null
        UpdateStore.clearCommittedSession(context)
        val ready = stateFlow.value as? UpdateState.Ready
        if (evictCache) {
            val path = ready?.path ?: UpdateStore.readyApk(context)?.path
            if (path != null) UpdateInstaller.deleteCachedApk(context, path)
            UpdateStore.clearReadyApk(context)
            if (ready != null) {
                stateFlow.value = UpdateState.Failed(message, ready.info)
            }
            return
        }
        if (ready != null) {
            stateFlow.value = ready.copy(installing = false, needsConfirmation = false, error = message)
        }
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

    /** A fresh process restores the verified APK an earlier process left ready only if strictly newer and hash-bound. */
    private fun restoreReady(app: Context) {
        if (stateFlow.value != UpdateState.Idle) return
        val stored = UpdateStore.readyApk(app) ?: return
        val file = UpdateInstaller.apkFile(app, stored.path)
        val newer = UpdatePolicy.isNewerSemver(stored.version, BuildConfig.VERSION_NAME)
        val hasHash = UpdatePolicy.isValidSha256Hex(stored.sha256)
        if (!newer || !hasHash || file == null) {
            file?.delete()
            UpdateStore.clearReadyApk(app)
            return
        }
        val info = UpdateInfo(current = BuildConfig.VERSION_NAME, latest = stored.version, available = true)
        stateFlow.compareAndSet(
            UpdateState.Idle,
            UpdateState.Ready(info, stored.path, needsPermission = false, sha256 = stored.sha256),
        )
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
                UpdateStore.setReadyApk(app, now.info.latest, now.path, now.sha256)
                installReady(app, userInitiated)
            }
            is UpdateState.Failed -> if (!userInitiated && announcedVersion != info.latest) {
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
        if (!UpdatePolicy.isNewerSemver(ready.info.latest, BuildConfig.VERSION_NAME)) {
            UpdateInstaller.deleteCachedApk(app, ready.path)
            UpdateStore.clearReadyApk(app)
            stateFlow.value = UpdateState.UpToDate(BuildConfig.VERSION_NAME)
            return UpdateInstaller.Outcome.InvalidFile
        }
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
                if (file == null || !UpdatePolicy.isValidSha256Hex(ready.sha256)) {
                    UpdateInstaller.deleteCachedApk(app, ready.path)
                    UpdateStore.clearReadyApk(app)
                    stateFlow.value = UpdateState.Failed("Update-Datei oder Prüfsumme fehlt – bitte erneut laden.", ready.info)
                    return UpdateInstaller.Outcome.InvalidFile
                }
                pendingConfirmation = null
                UpdateNotices.cancel(app)
                stateFlow.value = ready.copy(needsPermission = false, installing = true, needsConfirmation = false, error = null)
                try {
                    val sessionId = withContext(Dispatchers.IO) {
                        UpdateInstaller.commit(app, file, ready.sha256, plan)
                    }
                    UpdateStore.setCommittedSession(app, sessionId, System.currentTimeMillis())
                    Log.i(TAG, "update ${ready.info.latest} committed (session $sessionId, gentle=${plan.gentle})")
                } catch (e: UpdateInstaller.CorruptApkException) {
                    Log.w(TAG, "update ${ready.info.latest} failed SHA-256 revalidation", e)
                    UpdateInstaller.deleteCachedApk(app, ready.path)
                    UpdateStore.clearReadyApk(app)
                    UpdateStore.clearCommittedSession(app)
                    stateFlow.value = UpdateState.Failed(
                        e.message ?: "Update-Datei beschädigt – bitte erneut laden.",
                        ready.info,
                    )
                } catch (e: UpdateInstaller.InstallException) {
                    Log.w(TAG, "update ${ready.info.latest} not committed", e)
                    stateFlow.value = ready.copy(needsPermission = false, installing = false, error = e.message)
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
                val sha256 = result.sha256.trim().lowercase()
                if (!UpdatePolicy.isValidSha256Hex(sha256)) {
                    throw CoreException("internal", "Download ohne gültige SHA-256-Prüfsumme")
                }
                UpdateState.Ready(
                    info = info.copy(latest = result.version.ifBlank { info.latest }),
                    path = result.path,
                    needsPermission = false,
                    sha256 = sha256,
                )
            }
            "canceled" -> UpdateState.Available(info)
            else -> UpdateState.Failed(task.message?.takeIf { it.isNotBlank() } ?: "Download fehlgeschlagen", info)
        }
    } catch (e: CoreException) {
        UpdateState.Failed("Download fehlgeschlagen: ${e.message ?: e.kind}", info)
    }
}
