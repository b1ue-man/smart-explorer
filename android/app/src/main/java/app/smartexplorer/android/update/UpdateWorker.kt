package app.smartexplorer.android.update

import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import app.smartexplorer.android.prefs.AppPrefs
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * Hourly automatic update (plan 2026-12-03, E5): check, download a newer version and install it
 * without the app being opened. Does nothing while `AppPrefs.autoUpdateCheck` is off.
 */
class UpdateWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        if (!AppPrefs.autoUpdateCheck.value) return Result.success()
        // The run lives in the checker's scope: a stopped worker does not cut a download or commit short.
        UpdateChecker.launchAutomatic(applicationContext).join()
        return Result.success()
    }
}

/**
 * Plans [UpdateWorker] as unique periodic work (every hour, with network, KEEP) while
 * `AppPrefs.autoUpdateCheck` is on and cancels it when the setting is switched off. Started at
 * every process start ([start] follows the setting) and again after boot and package replacement.
 */
object UpdateSchedule {
    private const val WORK_NAME = "update-check"
    private const val INTERVAL_HOURS = 1L

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val watching = AtomicBoolean(false)

    /** Follows the setting for the life of the process; a repeated call plans once more. */
    fun start(context: Context) {
        val app = context.applicationContext
        if (!watching.compareAndSet(false, true)) {
            apply(app, AppPrefs.autoUpdateCheck.value)
            return
        }
        // StateFlow: the current value first, then every change.
        scope.launch { AppPrefs.autoUpdateCheck.collect { on -> apply(app, on) } }
    }

    private fun apply(context: Context, on: Boolean) {
        val workManager = WorkManager.getInstance(context)
        if (!on) {
            workManager.cancelUniqueWork(WORK_NAME)
            return
        }
        val request = PeriodicWorkRequestBuilder<UpdateWorker>(INTERVAL_HOURS, TimeUnit.HOURS)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        workManager.enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.KEEP, request)
    }
}
