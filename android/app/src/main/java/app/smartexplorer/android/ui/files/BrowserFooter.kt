package app.smartexplorer.android.ui.files

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.api.EditInfo
import app.smartexplorer.android.core.TaskInfo
import app.smartexplorer.android.ui.common.AllFilesAccessBanner
import app.smartexplorer.android.ui.transfers.TransferTasks
import app.smartexplorer.android.ui.transfers.TransfersBar
import app.smartexplorer.android.ui.vaults.SecureWindow

/** Pixel budget after measuring all three fixed regions. Leave the file list at least one row. */
internal fun changesBudget(height: Int, head: Int, summary: Int, tools: Int, row: Int, target: Int): Int {
    val rest = height - head - summary - tools - row
    if (rest < target) return 0
    return minOf(rest, maxOf(target, height / 3))
}

internal fun editRowKey(edit: EditInfo): String = "edit:${edit.editId}"

private enum class BrowserPart { Tools, Summary, Head, Guard, Changes, List }

/**
 * Measure actual controls and wrapping labels first. No onSizeChanged feedback loop, no
 * unbounded nested LazyColumn. A horizontal hinge can put the controls below the browser.
 */
@Composable
internal fun BrowserFooter(
    vm: FilesViewModel,
    tasks: List<TaskInfo>,
    active: BrowserTab?,
    access: Boolean,
    compact: Boolean,
    sensitive: Boolean,
    panePlan: FilePanePlan,
    heightPlan: FileHeightPlan,
    backEnabled: Boolean,
    head: @Composable (Boolean) -> Unit,
    summary: @Composable () -> Unit,
    files: @Composable () -> Unit,
) {
    val edits = vm.edits
    val hasExtras = edits.isNotEmpty() || !access
    var expanded by remember(hasExtras) { mutableStateOf(false) }
    val changes = rememberLazyListState()
    val minimum = fileRowHeight(compact)
    BackHandler(enabled = backEnabled && expanded) { expanded = false }

    SubcomposeLayout(Modifier.fillMaxSize()) { constraints ->
        val height = constraints.maxHeight
        val row = minimum.roundToPx()
        val target = 48.dp.roundToPx()
        val loose = constraints.copy(minHeight = 0)
        // Controls and edit cards must not straddle a vertical separating hinge.
        val inset = panePlan.firstWidth?.let { first ->
            if (first >= constraints.maxWidth.toDp().value - first - panePlan.gap) {
                Modifier.padding(end = (constraints.maxWidth.toDp() - first.dp).coerceAtLeast(0.dp))
            } else {
                Modifier.padding(start = (first + panePlan.gap).dp)
            }
        } ?: Modifier
        val lower = heightPlan.toolsStart?.dp?.roundToPx()?.coerceIn(0, height)
        val toolsLimit = if (lower != null) height - lower else (height - row - target).coerceAtLeast(target).coerceAtMost(height)
        val tools = subcompose(BrowserPart.Tools) {
            Column(inset.fillMaxWidth().verticalScroll(rememberScrollState())) {
                BrowserTools(vm, tasks, active, edits.size, hasExtras, expanded, onToggle = { expanded = !expanded })
            }
        }.single().measure(loose.copy(maxHeight = toolsLimit))
        val top = if (lower != null) (lower - heightPlan.gap.dp.roundToPx()).coerceAtLeast(0) else height - tools.height
        val summaryLimit = minOf(top / 3, (top - row - target).coerceAtLeast(0))
        val status = subcompose(BrowserPart.Summary) {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) { summary() }
        }.single().measure(loose.copy(maxHeight = summaryLimit))
        val headLimit = (top - status.height - row).coerceAtLeast(0)
        val header = subcompose(BrowserPart.Head) {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) { head(!expanded) }
        }.single().measure(loose.copy(maxHeight = headLimit))
        val inline = if (lower != null) {
            (height - lower - tools.height).takeIf { it >= target } ?: 0
        } else {
            changesBudget(height, header.height, status.height, tools.height, row, target)
        }
        val middle = (top - header.height - status.height).coerceAtLeast(0)
        val extraLimit = when {
            !hasExtras -> 0
            expanded -> middle
            else -> inline
        }
        // A single, stable holder for the activity. The collapsed button contains a count only.
        subcompose(BrowserPart.Guard) {
            if (sensitive || (extraLimit > 0 && edits.any { isSensitiveLocation(it.location) })) SecureWindow()
        }
        val extra = if (extraLimit == 0) null else subcompose(BrowserPart.Changes) {
            LazyColumn(state = changes, modifier = if (expanded) inset.fillMaxSize() else inset.fillMaxWidth()) {
                if (!access) item(key = "access") { AllFilesAccessBanner() }
                items(edits, key = ::editRowKey) { edit -> EditActions(vm, edit) }
            }
        }.single().measure(loose.copy(maxHeight = extraLimit))
        val inlineHeight = if (lower == null && !expanded) extra?.height ?: 0 else 0
        val listHeight = (middle - inlineHeight).coerceAtLeast(0)
        val list = if (expanded) null else subcompose(BrowserPart.List) {
            Box(Modifier.fillMaxSize()) { files() }
        }.single().measure(loose.copy(maxHeight = listHeight))
        layout(constraints.maxWidth, height) {
            header.placeRelative(0, 0)
            list?.placeRelative(0, header.height)
            status.placeRelative(0, top - inlineHeight - status.height)
            extra?.placeRelative(0, when {
                expanded -> header.height
                lower != null -> lower
                else -> top - inlineHeight
            })
            tools.placeRelative(0, height - tools.height)
        }
    }
}

@Composable
private fun EditActions(vm: FilesViewModel, edit: EditInfo) {
    EditCard(
        edit,
        onUpload = { vm.uploadEdit(edit, mode = "overwrite") },
        onDiscard = { vm.discardEdit(edit) },
    )
}

@Composable
private fun BrowserTools(
    vm: FilesViewModel,
    tasks: List<TaskInfo>,
    active: BrowserTab?,
    editCount: Int,
    hasExtras: Boolean,
    expanded: Boolean,
    onToggle: () -> Unit,
) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
            if (hasExtras) {
                TextButton(onClick = onToggle, modifier = Modifier.sizeIn(minWidth = 48.dp, minHeight = 48.dp)) {
                    Text(when {
                        expanded -> "Zurück zu Dateien"
                        editCount > 0 -> "Geänderte Dateien ($editCount)"
                        else -> "Dateizugriff"
                    })
                }
            }
            if (tasks.any { it.isActive && TransferTasks.isTransfer(it) }) {
                Box(Modifier.width(320.dp)) {
                    TransfersBar(tasks, onShow = { vm.sheet = FilesSheet.Transfers })
                }
            }
        }
        if (active != null && active.writableLocation != null && active.selection.isEmpty()) {
            NewItemFab { folder -> vm.requestCreate(active, folder) }
        }
    }
    vm.clip?.let { clip ->
        PasteBar(
            clip = clip,
            canPaste = active?.writableLocation != null,
            onPaste = { active?.let { vm.paste(it) } },
            onClear = { vm.clip = null },
        )
    }
}
