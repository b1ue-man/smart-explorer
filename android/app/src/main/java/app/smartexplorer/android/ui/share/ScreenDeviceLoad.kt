package app.smartexplorer.android.ui.share

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.ui.more.HintLine

/** Null = no successful response yet. An empty successful response is authoritative. */
internal data class ScreenDeviceLoad<T>(
    val generation: Long = 0,
    val devices: List<T>? = null,
    val loading: Boolean = true,
    val failure: String? = null,
) {
    val stale: Boolean get() = failure != null && devices != null

    fun start() = copy(generation = generation + 1, loading = true)
    fun read(id: Long, value: List<T>) =
        if (id == generation) copy(devices = value, loading = false, failure = null) else this

    fun failed(id: Long, reason: String) =
        if (id == generation) copy(loading = false, failure = reason) else this
}

/** Direct rows identify a contact; room rows additionally pin a member. Never match by name. */
internal data class ScreenAddress(val relation: String, val relationId: String, val deviceId: String?) {
    fun matches(kind: String?, relationKey: String?, deviceKey: String?): Boolean =
        relation == kind && relationId == relationKey && (deviceId == null || deviceId == deviceKey)
}

/** The host still checks every opening. Only an explicit "off" suppresses the control entry. */
internal fun offersScreenControl(control: String?): Boolean = control != "off"

@Composable
internal fun ScreenDeviceNotice(state: ScreenDeviceLoad<*>, retry: () -> Unit) {
    if (state.loading && state.devices == null) HintLine("Bildschirmgeräte werden geladen …")
    state.failure?.let {
        HintLine("Bildschirmgeräte konnten nicht geladen werden: $it")
        if (state.stale) HintLine("Letzter Stand – nicht aktuell")
        TextButton(onClick = retry, enabled = !state.loading, modifier = Modifier.padding(horizontal = 8.dp)) {
            Text("Erneut laden")
        }
    }
}
