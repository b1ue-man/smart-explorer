package app.smartexplorer.android.update

import android.content.pm.PackageInstaller

/**
 * Pure decisions of the automatic update (plan 2026-12-03, E5): which install path applies per API
 * level and permission state, what the periodic worker does in which state, how an install status
 * is handled, and SemVer ordering / SHA-256 format checks. No Android framework class is touched at
 * run time (status codes are compile-time constants), so JVM tests cover the whole table.
 */
internal object UpdatePolicy {
    /** `SessionParams.setRequireUserAction` exists from API 31 (S) on. */
    const val API_REQUIRE_USER_ACTION = 31

    /** `InstallConstraints.GENTLE_UPDATE` and `commitSessionAfterInstallConstraintsAreMet` from API 34 on. */
    const val API_GENTLE_UPDATE = 34

    /** How long a gentle update waits for the app to be idle before it is committed anyway. */
    const val GENTLE_TIMEOUT_MS = 6L * 60 * 60 * 1000

    /** Grace after [GENTLE_TIMEOUT_MS] for the timeout status and the plain commit to arrive. */
    const val SESSION_GRACE_MS = 60L * 60 * 1000

    sealed interface InstallPlan {
        /** "Unbekannte Apps installieren" is not allowed: lead the user to the system setting. */
        data object NeedsPermission : InstallPlan

        /**
         * A `PackageInstaller` session. [noUserAction] = `USER_ACTION_NOT_REQUIRED`; [gentle] =
         * commit with `GENTLE_UPDATE` after the constraints are met (at most [gentleTimeoutMs]).
         */
        data class Session(val noUserAction: Boolean, val gentle: Boolean, val gentleTimeoutMs: Long) : InstallPlan
    }

    /**
     * The install path for [sdk] and the permission state. A user-initiated install (the
     * "Installieren" button) commits at once; only the automatic install waits gently.
     */
    fun installPlan(sdk: Int, canInstallPackages: Boolean, userInitiated: Boolean): InstallPlan {
        if (!canInstallPackages) return InstallPlan.NeedsPermission
        val gentle = !userInitiated && sdk >= API_GENTLE_UPDATE
        return InstallPlan.Session(
            noUserAction = sdk >= API_REQUIRE_USER_ACTION,
            gentle = gentle,
            gentleTimeoutMs = if (gentle) GENTLE_TIMEOUT_MS else 0L,
        )
    }

    enum class AutoAction { Nothing, Check, Download, Install }

    /**
     * One step of the automatic run (periodic worker and UI start). [checked] = this run already
     * asked the feed; [sessionWaiting] = an install session of this app was committed recently and
     * still waits (gentle constraints or the user's confirmation).
     */
    fun autoAction(autoOn: Boolean, state: UpdateState, checked: Boolean, sessionWaiting: Boolean): AutoAction {
        if (!autoOn || sessionWaiting) return AutoAction.Nothing
        return when (state) {
            UpdateState.Checking, is UpdateState.Downloading -> AutoAction.Nothing
            is UpdateState.Ready -> if (state.installing) AutoAction.Nothing else AutoAction.Install
            is UpdateState.Available -> AutoAction.Download
            is UpdateState.Failed -> when {
                state.info != null -> AutoAction.Download
                checked -> AutoAction.Nothing
                else -> AutoAction.Check
            }
            UpdateState.Idle, is UpdateState.UpToDate -> if (checked) AutoAction.Nothing else AutoAction.Check
        }
    }

    /**
     * Whether a committed session still counts as waiting: it is alive and was committed less than
     * [GENTLE_TIMEOUT_MS] + [SESSION_GRACE_MS] ago. A clock set back (now < committedAt) counts as
     * expired, so a new session replaces it.
     */
    fun sessionWaiting(nowMs: Long, committedAtMs: Long, sessionAlive: Boolean): Boolean =
        sessionAlive && committedAtMs > 0 && nowMs >= committedAtMs && nowMs - committedAtMs < GENTLE_TIMEOUT_MS + SESSION_GRACE_MS

    enum class StatusAction { Installed, AskUser, CommitNow, Failed }

    /** Handling of `PackageInstaller.EXTRA_STATUS`. */
    fun statusAction(status: Int): StatusAction = when (status) {
        PackageInstaller.STATUS_SUCCESS -> StatusAction.Installed
        PackageInstaller.STATUS_PENDING_USER_ACTION -> StatusAction.AskUser
        PackageInstaller.STATUS_FAILURE_TIMEOUT -> StatusAction.CommitNow
        else -> StatusAction.Failed
    }

    /** Non-user-aborted installer failures evict the cached APK so broken/downgraded files never loop hourly. */
    fun shouldEvictCachedApkOnStatus(status: Int): Boolean =
        statusAction(status) == StatusAction.Failed && status != PackageInstaller.STATUS_FAILURE_ABORTED

    fun isValidSha256Hex(sha256: String): Boolean =
        sha256.length == 64 && sha256.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }

    private data class ParsedSemver(val core: List<Long>, val preRelease: List<String>)

    private fun parseSemver(raw: String): ParsedSemver? {
        val trimmed = raw.trim().removePrefix("v").removePrefix("V").substringBefore('+')
        if (trimmed.isEmpty()) return null
        val corePart = trimmed.substringBefore('-')
        val prePart = if ('-' in trimmed) trimmed.substringAfter('-') else ""
        val segments = corePart.split('.')
        if (segments.isEmpty() || segments.size > 4) return null
        val numbers = segments.map { part ->
            if (part.isEmpty() || !part.all(Char::isDigit)) return null
            part.toLongOrNull() ?: return null
        }
        val normalized = List(maxOf(3, numbers.size)) { index -> numbers.getOrElse(index) { 0L } }
        val pre = if (prePart.isEmpty()) emptyList() else prePart.split('.').also { if (it.any(String::isEmpty)) return null }
        return ParsedSemver(normalized, pre)
    }

    /**
     * Compares [left] and [right] per SemVer 2.0.0; returns `null` when either string is not a
     * valid version number.
     */
    fun compareSemver(left: String, right: String): Int? {
        val a = parseSemver(left) ?: return null
        val b = parseSemver(right) ?: return null
        val len = maxOf(a.core.size, b.core.size)
        for (i in 0 until len) {
            val av = a.core.getOrElse(i) { 0L }
            val bv = b.core.getOrElse(i) { 0L }
            if (av != bv) return av.compareTo(bv)
        }
        if (a.preRelease.isEmpty() && b.preRelease.isEmpty()) return 0
        if (a.preRelease.isEmpty()) return 1
        if (b.preRelease.isEmpty()) return -1
        val preLen = minOf(a.preRelease.size, b.preRelease.size)
        for (i in 0 until preLen) {
            val ap = a.preRelease[i]
            val bp = b.preRelease[i]
            if (ap == bp) continue
            val an = ap.takeIf { it.all(Char::isDigit) }?.toLongOrNull()
            val bn = bp.takeIf { it.all(Char::isDigit) }?.toLongOrNull()
            return when {
                an != null && bn != null -> an.compareTo(bn)
                an != null -> -1
                bn != null -> 1
                else -> ap.compareTo(bp)
            }
        }
        return a.preRelease.size.compareTo(b.preRelease.size)
    }

    /** `true` only when [candidate] and [current] are valid SemVer strings and `candidate > current`. */
    fun isNewerSemver(candidate: String, current: String): Boolean =
        (compareSemver(candidate, current) ?: -1) > 0
}
