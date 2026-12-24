package app.smartexplorer.android.ui.screen

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObject

/** The top bar owns the single bounded scroll range, including at most nine known stations. */
@Composable
internal fun ScreenChainDetails(stats: JsonObject?, expanded: Boolean, onExpanded: (Boolean) -> Unit) {
    TextButton(
        onClick = { onExpanded(!expanded) },
        modifier = Modifier.heightIn(min = 48.dp).semantics {
            stateDescription = if (expanded) "Ausgeklappt" else "Eingeklappt"
        },
    ) {
        Text("Bildkette", color = Color.White)
        Text(if (expanded) " ▴" else " ▾", color = Color.White)
    }
    if (!expanded) return
    val timing = ChainTiming.of(stats)
    Column(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
        val headingModifier = Modifier.padding(vertical = 4.dp).semantics { heading() }
        Text("Zeitwerte", headingModifier, style = MaterialTheme.typography.titleSmall)
        Text(timing.timingText(), style = MaterialTheme.typography.bodySmall)
        Text("Stationen", headingModifier, style = MaterialTheme.typography.titleSmall)
        if (timing.stations.isEmpty()) Text(NOT_REPORTED, style = MaterialTheme.typography.bodySmall)
        timing.stations.forEach { station ->
            Text(station.stationText(), style = MaterialTheme.typography.bodySmall)
        }
    }
}
