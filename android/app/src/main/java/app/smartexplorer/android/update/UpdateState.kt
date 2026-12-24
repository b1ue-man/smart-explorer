package app.smartexplorer.android.update

import app.smartexplorer.android.api.UpdateInfo

/** What the update card shows (spec F22). */
sealed interface UpdateState {
    /** Nothing checked in this process yet. */
    data object Idle : UpdateState

    data object Checking : UpdateState

    data class UpToDate(val current: String) : UpdateState

    data class Available(val info: UpdateInfo) : UpdateState

    /** [taskId] is `null` until the core accepted the download. */
    data class Downloading(val info: UpdateInfo, val taskId: String?) : UpdateState

    /**
     * Verified APK in `<cache>/update/`. [needsPermission] = "Unbekannte Apps installieren" missing;
     * [installing] = an install session holds the APK and waits for its result (plan 2026-12-03, E5);
     * [needsConfirmation] = Android asks the user to confirm the install; [error] = the last install
     * attempt failed, the APK stays for the next attempt.
     */
    data class Ready(
        val info: UpdateInfo,
        val path: String,
        val needsPermission: Boolean,
        val installing: Boolean = false,
        val needsConfirmation: Boolean = false,
        val error: String? = null,
        val sha256: String = "",
    ) : UpdateState

    /** [info] set: the download failed (retry downloads); otherwise the check failed. */
    data class Failed(val message: String, val info: UpdateInfo?) : UpdateState
}
