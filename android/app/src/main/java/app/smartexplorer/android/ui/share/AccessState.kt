package app.smartexplorer.android.ui.share

import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive

internal const val ACCESS_REFRESH_MS = 15_000L

/** Reading the overview never resolves a failed write. A failed read never erases a good overview. */
internal data class AccessState(
    val facts: AccessFacts? = null,
    val readError: String? = null,
    val actionError: String? = null,
    val reloads: Long = 0L,
    val loading: Boolean = true,
) {
    val firstLoad: Boolean get() = facts == null && readError == null && loading
    val stale: Boolean get() = facts != null && readError != null
    val storageMissing: Boolean get() = facts?.sharesFolders == true && facts.storageAccess == false
    val gaps = facts?.gaps.orEmpty().filter { it.kind != "rights_pending" }
    val visible: Boolean get() = firstLoad || readError != null || actionError != null ||
        storageMissing || gaps.isNotEmpty() || !facts?.notices.isNullOrEmpty() ||
        (facts?.reconfirm ?: 0) > 0 || !facts?.workerError.isNullOrBlank()

    fun retry() = copy(reloads = reloads + 1, loading = true)
    fun read(value: AccessFacts) = copy(facts = value, readError = null, loading = false)
    fun failed(reason: String) = copy(readError = reason, loading = false)
    fun actionFinished(error: String?) = copy(actionError = error).retry()
}

/** One immediate read per start/retry, then a single delay after each completed read. */
internal suspend fun pollAccess(
    wait: suspend (Long) -> Unit = { delay(it) },
    read: suspend () -> Unit,
) {
    while (true) {
        currentCoroutineContext().ensureActive()
        read()
        wait(ACCESS_REFRESH_MS)
    }
}
