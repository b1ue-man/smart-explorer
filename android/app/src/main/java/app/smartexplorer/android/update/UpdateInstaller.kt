package app.smartexplorer.android.update

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.IntentSender
import android.content.pm.PackageInstaller
import android.os.Build
import android.util.Log
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.security.MessageDigest

/**
 * Installs a downloaded update APK through a `PackageInstaller` session (plan 2026-12-03, E5):
 * `MODE_FULL_INSTALL` for this package, from API 31 on `USER_ACTION_NOT_REQUIRED`, from API 34 on
 * the automatic install waits for `InstallConstraints.GENTLE_UPDATE`. The staged APK is hashed
 * against its expected SHA-256 while streaming into `session.openWrite(...)` and verified before
 * `session.fsync` and `session.commit`.
 */
internal object UpdateInstaller {
    private const val TAG = "SmartExplorerUpdate"
    private const val UPDATE_DIR = "update"
    private const val APK_NAME = "base.apk"
    private const val STREAM_BUFFER_BYTES = 64 * 1024
    const val ACTION_STATUS = "app.smartexplorer.android.update.INSTALL_STATUS"
    const val EXTRA_OWN_SESSION_ID = "app.smartexplorer.android.update.SESSION_ID"

    enum class Outcome { Started, NeedsPermission, InvalidFile }

    /** The APK at [path] when it is a regular `.apk` file below `<cache>/update/`. */
    fun apkFile(context: Context, path: String): File? = try {
        val dir = File(context.cacheDir, UPDATE_DIR).canonicalFile
        val file = File(path).canonicalFile
        file.takeIf { it.path.startsWith(dir.path + File.separator) && it.isFile && it.name.endsWith(".apk", ignoreCase = true) }
    } catch (e: IOException) {
        Log.w(TAG, "update APK path not resolvable: $path", e)
        null
    }

    /** Deletes [path] only when it resolves to an owned `.apk` file below `<cache>/update/`. */
    fun deleteCachedApk(context: Context, path: String): Boolean =
        apkFile(context, path)?.delete() == true

    /**
     * Streams [input] into [out] while computing SHA-256 and verifying both [expectedSize] and
     * [expectedSha256] before the caller syncs or commits the installer session.
     */
    internal fun copyAndVerifySha256(
        input: InputStream,
        out: OutputStream,
        expectedSize: Long,
        expectedSha256: String,
    ) {
        if (expectedSize <= 0L) {
            throw CorruptApkException("Update-Datei ist leer oder ungültig.")
        }
        if (!UpdatePolicy.isValidSha256Hex(expectedSha256)) {
            throw CorruptApkException("Erwartete SHA-256-Prüfsumme für Update fehlt.")
        }
        val digest = MessageDigest.getInstance("SHA-256")
        val buffer = ByteArray(STREAM_BUFFER_BYTES)
        var written = 0L
        while (true) {
            val read = input.read(buffer)
            if (read < 0) break
            if (read == 0) continue
            written += read
            if (written > expectedSize) {
                throw CorruptApkException("Update-Datei wurde während der Übergabe verändert (Größenüberlauf).")
            }
            digest.update(buffer, 0, read)
            out.write(buffer, 0, read)
        }
        if (written != expectedSize) {
            throw CorruptApkException("Update-Datei wurde unvollständig gelesen ($written von $expectedSize Bytes).")
        }
        val actual = digest.digest().joinToString("") { "%02x".format(it.toInt() and 0xff) }
        if (!actual.equals(expectedSha256, ignoreCase = true)) {
            throw CorruptApkException("SHA-256-Prüfsumme der gecachten Update-APK stimmt nicht überein.")
        }
    }

    /**
     * Writes [file] into a new session, verifies [expectedSha256], and commits it per [plan];
     * blocking (call off the main thread). Earlier sessions of this app are abandoned first.
     */
    fun commit(
        context: Context,
        file: File,
        expectedSha256: String,
        plan: UpdatePolicy.InstallPlan.Session,
    ): Int {
        val expectedSize = file.length()
        if (expectedSize <= 0L || !UpdatePolicy.isValidSha256Hex(expectedSha256)) {
            throw CorruptApkException("Update-APK oder erwartete SHA-256-Prüfsumme ungültig.")
        }
        val installer = context.packageManager.packageInstaller
        abandonOwnSessions(installer)
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        params.setSize(expectedSize)
        if (plan.noUserAction && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        var sessionId = -1
        try {
            sessionId = installer.createSession(params)
            installer.openSession(sessionId).use { session ->
                session.openWrite(APK_NAME, 0, expectedSize).use { out ->
                    file.inputStream().use { input ->
                        copyAndVerifySha256(input, out, expectedSize, expectedSha256)
                    }
                    session.fsync(out)
                }
                val sender = statusSender(context, sessionId)
                if (plan.gentle && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    installer.commitSessionAfterInstallConstraintsAreMet(
                        sessionId,
                        sender,
                        PackageInstaller.InstallConstraints.GENTLE_UPDATE,
                        plan.gentleTimeoutMs,
                    )
                } else {
                    session.commit(sender)
                }
            }
            return sessionId
        } catch (e: CorruptApkException) {
            abandonQuietly(installer, sessionId)
            throw e
        } catch (e: IOException) {
            abandonQuietly(installer, sessionId)
            throw InstallException("Update-Datei nicht übergeben: ${e.message ?: e.javaClass.simpleName}", e)
        } catch (e: SecurityException) {
            abandonQuietly(installer, sessionId)
            throw InstallException("Installation abgelehnt: ${e.message ?: e.javaClass.simpleName}", e)
        } catch (e: IllegalArgumentException) {
            abandonQuietly(installer, sessionId)
            throw InstallException("Installation nicht gestartet: ${e.message ?: e.javaClass.simpleName}", e)
        } catch (e: IllegalStateException) {
            abandonQuietly(installer, sessionId)
            throw InstallException("Installation nicht gestartet: ${e.message ?: e.javaClass.simpleName}", e)
        }
    }

    /**
     * Commits [sessionId] again without constraints, after its gentle wait ran out
     * (`STATUS_FAILURE_TIMEOUT`). Returns `false` when the session is gone or refuses.
     */
    fun commitNow(context: Context, sessionId: Int): Boolean {
        val installer = context.packageManager.packageInstaller
        return try {
            installer.openSession(sessionId).use { it.commit(statusSender(context, sessionId)) }
            true
        } catch (e: IOException) {
            Log.w(TAG, "update session $sessionId not committed again", e)
            false
        } catch (e: SecurityException) {
            Log.w(TAG, "update session $sessionId not committed again", e)
            false
        } catch (e: IllegalArgumentException) {
            Log.w(TAG, "update session $sessionId not committed again", e)
            false
        }
    }

    /** Whether the install session [sessionId] still exists. */
    fun sessionAlive(context: Context, sessionId: Int): Boolean =
        context.packageManager.packageInstaller.getSessionInfo(sessionId) != null

    private fun statusSender(context: Context, sessionId: Int): IntentSender {
        val intent = Intent(context, UpdateInstallReceiver::class.java)
            .setAction(ACTION_STATUS)
            .setPackage(context.packageName)
            .putExtra(EXTRA_OWN_SESSION_ID, sessionId)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or
            (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0)
        return PendingIntent.getBroadcast(context, sessionId, intent, flags).intentSender
    }

    private fun abandonOwnSessions(installer: PackageInstaller) {
        for (info in installer.mySessions) abandonQuietly(installer, info.sessionId)
    }

    private fun abandonQuietly(installer: PackageInstaller, sessionId: Int) {
        if (sessionId < 0) return
        try {
            installer.abandonSession(sessionId)
        } catch (e: SecurityException) {
            Log.w(TAG, "update session $sessionId not abandoned", e)
        }
    }

    open class InstallException(message: String, cause: Throwable? = null) : Exception(message, cause)

    class CorruptApkException(message: String, cause: Throwable? = null) : InstallException(message, cause)
}
