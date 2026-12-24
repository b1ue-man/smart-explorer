@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package app.smartexplorer.android.ui.viewer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

internal data class FindBarValue(
    val pattern: String = "",
    val regex: Boolean = false,
    val matchCase: Boolean = false,
    val notice: String = "",
) {
    /** Each edit invalidates the previous result, including a change of either option. */
    fun edited(pattern: String = this.pattern, regex: Boolean = this.regex, matchCase: Boolean = this.matchCase) =
        FindBarValue(pattern, regex, matchCase)
}

internal fun findNotice(line: Long?, wrapped: Boolean, backward: Boolean): String {
    if (line == null) return "Nicht gefunden"
    val result = "Zeile ${line + 1}"
    if (!wrapped) return result
    val restart = if (backward) "Dateiende" else "Dateianfang"
    return "$result (Suche am $restart fortgesetzt)"
}

@Composable
internal fun TextFindBar(state: TextViewerState, onFound: (Long) -> Unit) {
    var value by remember { mutableStateOf(FindBarValue()) }
    val searches = rememberCoroutineScope()
    val scroll = rememberScrollState()
    fun edit(next: FindBarValue) {
        searches.coroutineContext.cancelChildren()
        value = next
        state.clearMatch()
    }
    fun run(backward: Boolean) {
        val query = value
        if (query.pattern.isEmpty()) return
        searches.launch {
            val found = state.find(query.pattern, query.regex, query.matchCase, backward, fromTop = 0)
            if (!isActive) return@launch
            value = query.copy(notice = findNotice(found?.line, found?.wrapped == true, backward))
            found?.let { onFound(it.line) }
        }
    }

    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
        // Leave room for the document if possible. With a short IME viewport the
        // controls scroll together; changing width never replaces the focused field.
        val limit = (maxHeight - 48.dp).coerceAtLeast(72.dp)
        Column(Modifier.fillMaxWidth().heightIn(max = limit).verticalScroll(scroll)) {
            FindField(value.pattern, onChange = { edit(value.edited(pattern = it)) }, onFind = ::run)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FindOption("Regex", value.regex) { edit(value.edited(regex = it)) }
                FindOption("Groß/Klein", value.matchCase) { edit(value.edited(matchCase = it)) }
            }
            if (value.notice.isNotEmpty()) {
                Text(
                    value.notice,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.fillMaxWidth().padding(bottom = 4.dp)
                        .semantics { liveRegion = LiveRegionMode.Polite },
                )
                LaunchedEffect(value.notice) { scroll.scrollTo(scroll.maxValue) }
            }
        }
    }
}

/** Real navigation width plus a field wide enough for its hint, all in pixels. */
internal fun findFieldWidth(available: Int, minimum: Int, navigation: Int, gap: Int): Int =
    (available - navigation - gap).takeIf { it >= minimum } ?: available

@Composable
private fun FindField(pattern: String, onChange: (String) -> Unit, onFind: (Boolean) -> Unit) {
    val hint = "Suchen in der Datei"
    val style = MaterialTheme.typography.bodyLarge
    val hintWidth = rememberTextMeasurer().measure(hint, style, softWrap = false).size.width
    Layout(
        modifier = Modifier.fillMaxWidth(),
        content = {
            OutlinedTextField(
                value = pattern,
                onValueChange = onChange,
                placeholder = { Text(hint, style = style) },
                singleLine = true,
                textStyle = style,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { onFind(false) }),
                modifier = Modifier.fillMaxWidth(),
            )
            FlowRow(horizontalArrangement = Arrangement.End) {
                TextButton(onClick = { onFind(true) }) { Text("Zurück") }
                TextButton(onClick = { onFind(false) }) { Text("Weiter") }
            }
        },
    ) { children, constraints ->
        val width = constraints.maxWidth
        val loose = constraints.copy(minWidth = 0, minHeight = 0)
        val nav = children[1].measure(loose)
        val fieldWidth = findFieldWidth(width, hintWidth + 2 * 16.dp.roundToPx(), nav.width, 8.dp.roundToPx())
        val field = children[0].measure(loose.copy(minWidth = fieldWidth, maxWidth = fieldWidth))
        val inline = fieldWidth < width
        val height = if (inline) maxOf(field.height, nav.height) else field.height + nav.height
        layout(width, height) {
            field.placeRelative(0, if (inline) (height - field.height) / 2 else 0)
            nav.placeRelative(width - nav.width, if (inline) (height - nav.height) / 2 else field.height)
        }
    }
}

@Composable
private fun FindOption(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.heightIn(min = 48.dp)
            .toggleable(value = checked, role = Role.Checkbox, onValueChange = onChange)
            .padding(horizontal = 8.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked = checked, onCheckedChange = null)
        Text(label)
    }
}
