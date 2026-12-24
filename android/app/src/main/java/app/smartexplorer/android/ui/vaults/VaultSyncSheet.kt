// material3: ModalBottomSheet and FilterChip may still be experimental (docs/refs/compose-material3.md §0).
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)

package app.smartexplorer.android.ui.vaults

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.api.VaultApi
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.ui.common.Snackbars
import app.smartexplorer.android.ui.files.secureSheetProperties
import app.smartexplorer.android.ui.picker.LocationPickerDialog
import kotlinx.coroutines.launch

// Keep the existing five non-password form values across recreation. A restored picker
// always receives a new identity; callbacks cannot be restored from a previous window.
private fun draftSaver(source: String) = listSaver<VaultSyncDraft, String>(
    save = {
        listOf(it.confirmed.kind, it.confirmed.with.orEmpty(), it.name, it.direction.value, (it.pending != null).toString())
    },
    restore = { fields ->
        if (fields.size != 5) return@listSaver null
        val target = when (fields[0]) {
            "replica" -> VaultSyncTarget.Replica
            "site" -> VaultSyncTarget.Site(fields[1])
            "location" -> VaultSyncTarget.Location(fields[1])
            else -> return@listSaver null
        }
        val direction = VaultSyncDirection.entries.firstOrNull { it.value == fields[3] } ?: return@listSaver null
        val draft = VaultSyncDraft(source, fields[2], direction, target)
        if (fields[4].toBoolean()) draft.openPicker() else draft
    },
)

/**
 * „Tresor-Sync einrichten“ (U31-12, T15): the second side is a new copy se keeps, a new or empty
 * folder, or another entered site of the same vault; the job moves only encrypted files and goes
 * through `vault.syncCreate` (fixed vault values, C5), never through the general job editor.
 */
@Composable
fun VaultSyncSheet(vm: VaultViewModel, siteId: String, onDismiss: () -> Unit) {
    key(siteId) { SiteSyncSheet(vm, siteId, onDismiss) }
}

@Composable
private fun SiteSyncSheet(vm: VaultViewModel, siteId: String, onDismiss: () -> Unit) {
    val scope = rememberCoroutineScope()
    val group = vm.groups.firstOrNull { group -> group.sites.any { it.site == siteId } }
    val others = group?.sites?.filter { it.site != siteId }.orEmpty()
    var draft by rememberSaveable(siteId, stateSaver = draftSaver(siteId)) {
        mutableStateOf(VaultSyncDraft(siteId, "Tresor ${vm.label(siteId)}"))
    }
    var working by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val nameFocus = remember { FocusRequester() }
    val folderFocus = remember { FocusRequester() }
    val targetFocus = remember { FocusRequester() }
    val target = draft.confirmed
    val editable = !working && draft.pending == null

    fun submit() {
        if (working) return
        val request = draft.submission() ?: return
        val confirmed = request.confirmed
        working = true
        error = null
        scope.launch {
            try {
                VaultApi.syncCreate(request.source, confirmed.kind, confirmed.with, request.name, request.direction.value)
                Snackbars.show(VaultTexts.SYNC_CREATED)
                vm.reload()
                onDismiss()
            } catch (e: CoreException) {
                error = VaultTexts.errorText(e.kind, e.message.orEmpty())
            } finally {
                working = false
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        properties = secureSheetProperties(true),
    ) {
        VaultForm(
            title = VaultTexts.SYNC_TITLE,
            onCancel = onDismiss,
            primaryAction = { Button(enabled = editable, onClick = { submit() }) { Text("Einrichten") } },
        ) {
            var pickerWasOpen by remember { mutableStateOf(false) }
            LaunchedEffect(draft.pending) {
                if (pickerWasOpen && editable) folderFocus.requestFocus()
                pickerWasOpen = draft.pending != null
            }
            LaunchedEffect(error, working) {
                if (error != null && editable) {
                    when (target) {
                        is VaultSyncTarget.Location -> folderFocus
                        is VaultSyncTarget.Site -> if (others.any { it.site == target.id }) targetFocus else nameFocus
                        VaultSyncTarget.Replica -> nameFocus
                    }.requestFocus()
                }
            }
            OutlinedTextField(
                value = draft.name,
                onValueChange = { draft = draft.copy(name = it) },
                label = { Text("Name") },
                enabled = editable,
                singleLine = true,
                modifier = Modifier.fillMaxWidth().focusRequester(nameFocus),
            )
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = target == VaultSyncTarget.Replica,
                    enabled = editable,
                    onClick = { draft = draft.replica() },
                    label = { Text(VaultTexts.SYNC_REPLICA) },
                )
                FilterChip(
                    selected = target is VaultSyncTarget.Location,
                    enabled = editable,
                    onClick = { draft = draft.openPicker() },
                    label = { Text(VaultTexts.SYNC_FOLDER) },
                    modifier = Modifier.focusRequester(folderFocus),
                )
                others.forEach { other ->
                    val selected = target is VaultSyncTarget.Site && target.id == other.site
                    FilterChip(
                        selected = selected,
                        enabled = editable,
                        onClick = { draft = draft.site(other.site) },
                        label = { Text(other.label.ifBlank { other.site }) },
                        modifier = if (selected) Modifier.focusRequester(targetFocus) else Modifier,
                    )
                }
            }
            if (target is VaultSyncTarget.Location) Text(target.locator, style = MaterialTheme.typography.bodySmall)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                VaultSyncDirection.entries.forEach { direction ->
                    FilterChip(
                        selected = draft.direction == direction,
                        enabled = editable,
                        onClick = { draft = draft.copy(direction = direction) },
                        label = { Text(direction.label) },
                    )
                }
            }
            Text(VaultTexts.SYNC_CONFIRM, style = MaterialTheme.typography.bodySmall)
            error?.let { VaultFormError(it) }
        }
    }
    draft.pending?.let { picker ->
        DisposableEffect(picker) {
            onDispose { draft = draft.finishPicker(picker, null) }
        }
        LocationPickerDialog(
            title = VaultTexts.SYNC_FOLDER,
            initialLocation = picker.with,
            confirmLabel = VaultTexts.CHOOSE_PLACE,
            sensitive = true,
            onPick = { draft = draft.finishPicker(picker, it) },
            onDismiss = { draft = draft.finishPicker(picker, null) },
        )
    }
}
