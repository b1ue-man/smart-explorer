package app.smartexplorer.android.update

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.util.Log

/**
 * Status of an update install session (plan 2026-12-03, E5), sent by the system through the
 * explicit mutable PendingIntent of [UpdateInstaller]: success, the user's confirmation, the end of
 * the gentle wait (commit again at once) or a failure (the APK stays for the next attempt).
 */
class UpdateInstallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != UpdateInstaller.ACTION_STATUS) return
        val app = context.applicationContext
        val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        val message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
        val sessionId = intent.getIntExtra(
            PackageInstaller.EXTRA_SESSION_ID,
            intent.getIntExtra(UpdateInstaller.EXTRA_OWN_SESSION_ID, -1),
        )
        when (UpdatePolicy.statusAction(status)) {
            UpdatePolicy.StatusAction.Installed -> UpdateChecker.onInstalled(app)
            UpdatePolicy.StatusAction.AskUser -> {
                val confirm = confirmIntent(intent)
                if (confirm == null) {
                    UpdateChecker.onInstallFailed(app, "Android verlangt eine Bestätigung, nannte aber keinen Dialog.")
                } else {
                    UpdateChecker.onNeedsConfirmation(app, confirm)
                }
            }
            UpdatePolicy.StatusAction.CommitNow -> {
                Log.i(TAG, "gentle update wait ended for session $sessionId; committing now")
                if (sessionId < 0 || !UpdateInstaller.commitNow(app, sessionId)) {
                    UpdateChecker.onInstallFailed(app, "Installation nach der Wartezeit nicht gestartet.")
                }
            }
            UpdatePolicy.StatusAction.Failed ->
                UpdateChecker.onInstallFailed(
                    app,
                    "Installation fehlgeschlagen ($status)${message?.let { ": $it" } ?: ""}",
                    evictCache = UpdatePolicy.shouldEvictCachedApkOnStatus(status),
                )
        }
    }

    private fun confirmIntent(intent: Intent): Intent? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_INTENT)
        }

    private companion object {
        const val TAG = "SmartExplorerUpdate"
    }
}
