package app.smartexplorer.android.update

import android.app.ActivityManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.core.app.NotificationCompat
import app.smartexplorer.android.R
import app.smartexplorer.android.system.Notifications
import app.smartexplorer.android.ui.AppNav
import app.smartexplorer.android.ui.NavRequest
import app.smartexplorer.android.ui.common.Snackbars

/**
 * Notifications of the update (channel "updates", one id): a version is available but its
 * download failed, "Unbekannte Apps installieren" is missing (tap opens the system setting) and
 * Android asks to confirm the install (tap opens the system confirmation, plan 2026-12-03, E5).
 */
internal object UpdateNotices {
    private const val CODE_OPEN_UPDATE = 2201
    private const val CODE_INSTALL_PERMISSION = 2202
    private const val CODE_CONFIRM = 2203

    /** Notification plus an in-app hint; both lead to the update card. */
    fun available(context: Context, version: String) {
        val open = PendingIntent.getActivity(
            context,
            CODE_OPEN_UPDATE,
            AppNav.intentFor(context, NavRequest.ShowUpdate),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        post(context, "Version $version verfügbar", "Antippen, um Smart Explorer zu aktualisieren", open)
        Snackbars.show("Version $version verfügbar", "Anzeigen") { AppNav.send(NavRequest.ShowUpdate) }
    }

    /** "Unbekannte Apps installieren" is missing: the tap opens that system setting for this app. */
    fun needsPermission(context: Context, version: String) {
        val settings = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val open = PendingIntent.getActivity(
            context,
            CODE_INSTALL_PERMISSION,
            settings,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        post(context, "Version $version bereit", "Antippen und „Unbekannte Apps installieren“ erlauben", open)
    }

    /**
     * Android asks the user to confirm the install: started at once while the app's UI is in the
     * foreground, otherwise (or when that start fails) a notification whose tap starts [confirm].
     */
    fun confirm(context: Context, confirm: Intent, version: String?) {
        val launch = Intent(confirm).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (uiInForeground()) {
            try {
                context.startActivity(launch)
                return
            } catch (e: RuntimeException) {
                // ActivityNotFoundException or a refused background start: fall back to the notification.
            }
        }
        val open = PendingIntent.getActivity(
            context,
            CODE_CONFIRM,
            launch,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val title = if (version.isNullOrBlank()) "Update bereit" else "Version $version bereit"
        post(context, title, "Antippen, um die Installation zu bestätigen", open)
    }

    fun cancel(context: Context) = Notifications.cancel(context, Notifications.ID_UPDATE)

    /** A visible activity of this process (`IMPORTANCE_FOREGROUND`), not only a foreground service. */
    private fun uiInForeground(): Boolean {
        val info = ActivityManager.RunningAppProcessInfo()
        ActivityManager.getMyMemoryState(info)
        return info.importance == ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
    }

    private fun post(context: Context, title: String, text: String, open: PendingIntent) {
        val notification = NotificationCompat.Builder(context, Notifications.CHANNEL_UPDATES)
            .setSmallIcon(R.drawable.ic_update)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        Notifications.notify(context, Notifications.ID_UPDATE, notification)
    }
}
