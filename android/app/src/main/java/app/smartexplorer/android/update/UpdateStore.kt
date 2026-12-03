package app.smartexplorer.android.update

import android.content.Context
import android.content.SharedPreferences

/**
 * What the automatic update keeps across process starts (plan 2026-12-03, E5): the verified APK
 * that is ready (version and path, so a new process installs it without a new download) and the
 * install session committed last (id and time, so a new process does not replace a session that
 * still waits for its gentle constraints or the user's confirmation).
 */
internal object UpdateStore {
    private const val FILE = "update_install"
    private const val KEY_READY_VERSION = "readyVersion"
    private const val KEY_READY_PATH = "readyPath"
    private const val KEY_SESSION_ID = "sessionId"
    private const val KEY_COMMITTED_AT = "committedAtMs"

    data class ReadyApk(val version: String, val path: String)

    data class CommittedSession(val id: Int, val committedAtMs: Long)

    private fun prefs(context: Context): SharedPreferences =
        context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    fun readyApk(context: Context): ReadyApk? {
        val p = prefs(context)
        val version = p.getString(KEY_READY_VERSION, null) ?: return null
        val path = p.getString(KEY_READY_PATH, null) ?: return null
        return ReadyApk(version, path)
    }

    fun setReadyApk(context: Context, version: String, path: String) {
        prefs(context).edit().putString(KEY_READY_VERSION, version).putString(KEY_READY_PATH, path).apply()
    }

    fun clearReadyApk(context: Context) {
        prefs(context).edit().remove(KEY_READY_VERSION).remove(KEY_READY_PATH).apply()
    }

    fun committedSession(context: Context): CommittedSession? {
        val p = prefs(context)
        val id = p.getInt(KEY_SESSION_ID, -1)
        if (id < 0) return null
        return CommittedSession(id, p.getLong(KEY_COMMITTED_AT, 0L))
    }

    fun setCommittedSession(context: Context, id: Int, committedAtMs: Long) {
        prefs(context).edit().putInt(KEY_SESSION_ID, id).putLong(KEY_COMMITTED_AT, committedAtMs).apply()
    }

    fun clearCommittedSession(context: Context) {
        prefs(context).edit().remove(KEY_SESSION_ID).remove(KEY_COMMITTED_AT).apply()
    }

    /** After the package was replaced or the ready APK is gone: nothing is pending any more. */
    fun clearAll(context: Context) {
        prefs(context).edit().clear().apply()
    }
}
