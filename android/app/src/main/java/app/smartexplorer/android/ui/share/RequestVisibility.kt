package app.smartexplorer.android.ui.share

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.flow.collectLatest

internal fun isOpenRequest(canAccept: Boolean, canReject: Boolean): Boolean = canAccept || canReject

internal fun requestBadgeLabel(count: Int): String =
    if (count == 1) "1 neue Anfrage" else "$count neue Anfragen"

/**
 * A report is an absolute count, not a delta. Until a status read STARTED after that
 * report succeeds, the cached block cannot acknowledge it (even at the same count).
 * Only IDs still open survive reconciliation. A reused ID after closure is new again.
 */
internal data class RequestVisibility(
    val revision: Long = 0,
    private val reported: Int? = null,
    private val open: Set<String> = emptySet(),
    private val seen: Set<String> = emptySet(),
) {
    val openCount: Int get() = reported ?: open.size
    val unseenCount: Int get() = reported ?: (open.size - seen.size)
    val confirmed: Boolean get() = reported == null
    val itemKey: String get() = "Requests:$revision"

    fun report(count: Int): RequestVisibility =
        copy(revision = revision + 1, reported = count.coerceAtLeast(0))

    fun reconcile(startRevision: Long, ids: Set<String>): RequestVisibility {
        if (startRevision != revision || (confirmed && ids == open)) return this
        return RequestVisibility(revision + 1, null, ids, seen.intersect(ids))
    }

    fun shown(key: String, visible: Boolean): RequestVisibility =
        if (visible && confirmed && itemKey == key && unseenCount > 0) copy(seen = open) else this
}

/** Exclude a prefetched item, an edge sliver or a block merely passed during a fling. */
internal fun requestInView(
    active: Boolean, covered: Boolean, scrolling: Boolean, offset: Int, size: Int,
    viewportStart: Int, viewportEnd: Int, minimum: Int,
): Boolean {
    if (!active || covered || scrolling || size <= 0 || viewportEnd <= viewportStart) return false
    val overlap = minOf(offset + size, viewportEnd) - maxOf(offset, viewportStart)
    return overlap >= minOf(minimum, size, viewportEnd - viewportStart).coerceAtLeast(1)
}

/** Observe layout, not composition: LazyColumn may precompose a block far outside the viewport. */
@Composable
internal fun ObserveRequests(
    vm: ShareViewModel, list: LazyListState, active: Boolean, covered: Boolean,
) {
    val owner = LocalLifecycleOwner.current
    val window = LocalWindowInfo.current
    val minimum = with(LocalDensity.current) { 48.dp.roundToPx() }
    val requests = vm.requests
    val key = requests.itemKey
    val eligible = active && !covered && requests.confirmed && requests.unseenCount > 0
    LaunchedEffect(owner, list, vm, window, eligible, key, minimum) {
        if (!eligible) return@LaunchedEffect
        owner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            fun visible(): Boolean {
                val layout = list.layoutInfo
                val item = layout.visibleItemsInfo.firstOrNull { it.key == key } ?: return false
                return requestInView(
                    window.isWindowFocused, vm.loadError != null, list.isScrollInProgress,
                    item.offset, item.size, layout.viewportStartOffset, layout.viewportEndOffset, minimum,
                )
            }
            snapshotFlow { visible() }.collectLatest { inView ->
                if (inView) {
                    // A newly placed item must survive a frame, including overlay changes.
                    withFrameNanos { }
                    if (visible()) vm.requestsShown(key)
                }
            }
        }
    }
}
