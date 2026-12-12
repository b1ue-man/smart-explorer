package app.smartexplorer.android.ui.sync

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import app.smartexplorer.android.api.SyncChoice
import app.smartexplorer.android.api.SyncJob

/** The original visible draft, before any input. Only changes relative to it are sent. */
internal data class PartnerEditorState(
    val row: PartnerRow,
    val baseline: SyncJob,
)

internal val LocalPartnerEditor = staticCompositionLocalOf<PartnerEditorState?> { null }

@Composable
internal fun PartnerTextField(
    draft: JobDraft,
    field: String,
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    error: String? = null,
    hint: String? = null,
    number: Boolean = false,
    singleLine: Boolean = true,
    minLines: Int = 1,
) {
    val rules = LocalPartnerEditor.current?.row?.rules(draft.direction)
    val reason = rules?.locked?.get(field)
    if (reason == null || value != partnerBaselineField(field)) {
        // If a direction change locks a previously edited value, it must still be
        // possible to restore it. Native validation refuses other locked values.
        val support = listOfNotNull(reason ?: rules?.limits?.get(field), hint).joinToString(" ").ifBlank { null }
        FormTextField(label, value, onValueChange, modifier, error, support, number, singleLine, minLines)
    } else {
        PartnerReadOnly(label, value, reason, modifier)
    }
}

@Composable
private fun partnerBaselineField(field: String): String? {
    val job = LocalPartnerEditor.current?.baseline ?: return null
    return when (field) {
        "modifyWindowSec" -> job.modifyWindowSec.toString()
        "ignore" -> job.ignore.joinToString("\n")
        "filterMinSizeKb" -> job.filterMinSizeKb.toString()
        "filterMaxSizeKb" -> job.filterMaxSizeKb.toString()
        "filterMinAgeDays" -> job.filterMinAgeDays.toString()
        "filterMaxAgeDays" -> job.filterMaxAgeDays.toString()
        "retainDays" -> job.retainDays.toString()
        "retainCount" -> job.retainCount.toString()
        "maxDelete" -> job.maxDelete.toString()
        "maxDeletePct" -> job.maxDeletePct.toString()
        "maxDeleteMin" -> job.maxDeleteMin.toString()
        "runBefore" -> job.runBefore
        "runAfter" -> job.runAfter
        "runCleanup" -> job.runCleanup
        else -> null
    }
}

@Composable
internal fun PartnerSwitch(
    draft: JobDraft,
    field: String,
    label: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    hint: String? = null,
) {
    val rules = LocalPartnerEditor.current?.row?.rules(draft.direction)
    val reason = rules?.locked?.get(field) ?: rules?.denied?.get(field)?.get((!checked).toString())
    SwitchRow(label, checked, onCheckedChange, hint = reason ?: hint, enabled = reason == null)
}

@Composable
internal fun PartnerChoice(
    draft: JobDraft,
    field: String,
    label: String,
    choices: List<SyncChoice>,
    selected: String,
    error: String?,
    onSelect: (String) -> Unit,
) {
    val rules = LocalPartnerEditor.current?.row?.rules(draft.direction)
    val denied = rules?.denied?.get(field).orEmpty()
    val fixed = rules?.locked?.get(field)
    val current = choices.firstOrNull { it.value == selected }?.label ?: selected
    if (fixed != null || (denied.isNotEmpty() && choices.none { it.value != selected && it.value !in denied })) {
        PartnerReadOnly(label, current, fixed ?: denied.values.first())
    } else if (denied.isEmpty()) {
        ChoiceRow(label, choices, selected, onSelect, error = error)
    } else {
        var open by remember { mutableStateOf(false) }
        Column {
            OutlinedButton(onClick = { open = true }) { Text("$label: $current") }
            DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                choices.forEach { choice ->
                    val reason = denied[choice.value].takeIf { choice.value != selected }
                    DropdownMenuItem(
                        text = {
                            Column {
                                Text(choice.label)
                                reason?.let { HintText(it) }
                            }
                        },
                        enabled = reason == null,
                        onClick = {
                            open = false
                            onSelect(choice.value)
                        },
                    )
                }
            }
            error?.let { ErrorText(it) }
        }
    }
}

@Composable
internal fun PartnerReadOnly(label: String, value: String, reason: String, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth()) {
        Text("$label: ${value.ifBlank { "–" }}")
        HintText(reason)
    }
}
