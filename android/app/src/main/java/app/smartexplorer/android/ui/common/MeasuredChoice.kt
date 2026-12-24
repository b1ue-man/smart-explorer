@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)

package app.smartexplorer.android.ui.common

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp

/** Budget for the smallest equal-weight segment, in physical pixels, including both insets. */
internal fun segmentsFit(
    available: Int,
    labels: List<Int>,
    padding: Int,
    mark: Int,
    minimum: Int,
): Boolean {
    if (labels.isEmpty()) return false
    val segment = available / labels.size
    return segment >= minimum && labels.all { it <= segment - padding - mark }
}

/** A presentation switch never writes the selection. Options retain their original value and order. */
@Composable
fun <T> MeasuredChoice(
    options: List<Pair<T, String>>,
    selected: T,
    modifier: Modifier = Modifier,
    onSelect: (T) -> Unit,
) {
    if (options.isEmpty()) return
    val measurer = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelLarge
    val insets = SegmentedButtonDefaults.ContentPadding
    val direction = LocalLayoutDirection.current
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val widths = options.map { (_, label) -> measurer.measure(label, style, softWrap = false).size.width }
        val fits = with(LocalDensity.current) {
            segmentsFit(
                available = constraints.maxWidth,
                labels = widths,
                padding = insets.calculateLeftPadding(direction).roundToPx() + insets.calculateRightPadding(direction).roundToPx(),
                // Material reserves its icon slot and 8 dp gap even for an unselected segment.
                mark = SegmentedButtonDefaults.IconSize.roundToPx() + 8.dp.roundToPx(),
                minimum = 48.dp.roundToPx(),
            )
        }
        if (fits) {
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth(), space = 0.dp) {
                options.forEachIndexed { index, (value, label) ->
                    SegmentedButton(
                        selected = selected == value,
                        onClick = { onSelect(value) },
                        modifier = Modifier.heightIn(min = 48.dp),
                        shape = SegmentedButtonDefaults.itemShape(index, options.size),
                        label = { Text(label, style = style) },
                    )
                }
            }
        } else {
            Column(Modifier.fillMaxWidth().selectableGroup()) {
                options.forEach { (value, label) ->
                    val checked = value == selected
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 48.dp)
                            .selectable(selected = checked, role = Role.RadioButton, onClick = { onSelect(value) })
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(selected = checked, onClick = null)
                        Text(label, style = style)
                    }
                }
            }
        }
    }
}
