@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class, androidx.compose.material3.ExperimentalMaterial3Api::class)

package app.smartexplorer.android.ui.common

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.AlertDialogDefaults
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.smartexplorer.android.ui.files.secureDialogProperties

/**
 * Confirmation dialog. [destructive] colors the confirm button with the error color (delete,
 * overwrite, remove). [onConfirm] does not dismiss; the caller hides the dialog.
 */
@Composable
fun ConfirmDialog(
    title: String,
    message: String,
    confirmLabel: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    dismissLabel: String = "Abbrechen",
    destructive: Boolean = false,
    sensitive: Boolean = false,
) {
    DecisionDialog(
        onDismissRequest = onDismiss,
        properties = secureDialogProperties(sensitive = sensitive),
        title = title,
        text = { Text(message) },
        confirmButton = {
            TextButton(
                onClick = onConfirm,
                colors = if (destructive) {
                    ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)
                } else {
                    ButtonDefaults.textButtonColors()
                },
            ) { Text(confirmLabel) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(dismissLabel) } },
    )
}

/**
 * One window and one measured action area. The title travels with the decision text:
 * even a long name cannot push the last line or the actions out of reach. Lists use
 * the same viewport, not a LazyColumn nested inside a scrolling form.
 */
@Composable
internal fun DecisionDialog(
    title: String,
    onDismissRequest: () -> Unit,
    confirmButton: @Composable () -> Unit,
    dismissButton: @Composable () -> Unit = {},
    properties: DialogProperties = DialogProperties(),
    icon: (@Composable () -> Unit)? = null,
    text: @Composable () -> Unit = {},
    rows: (LazyListScope.() -> Unit)? = null,
) {
    Dialog(onDismissRequest = onDismissRequest, properties = properties) {
        Surface(
            modifier = Modifier.widthIn(max = 560.dp).semantics { paneTitle = title },
            shape = AlertDialogDefaults.shape,
            color = AlertDialogDefaults.containerColor,
            tonalElevation = AlertDialogDefaults.TonalElevation,
        ) {
            val footer: @Composable () -> Unit = {
                FlowRow(
                    Modifier.fillMaxWidth().padding(top = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                ) {
                    dismissButton()
                    confirmButton()
                }
            }
            val headingAndText: @Composable () -> Unit = {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (icon != null) Box(Modifier.align(Alignment.CenterHorizontally)) { icon() }
                    Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
                    ProvideTextStyle(MaterialTheme.typography.bodyMedium) { text() }
                }
            }
            val inset = Modifier.padding(horizontal = 20.dp, vertical = 16.dp)
            if (rows == null) {
                AdaptiveForm(inset, footer) { headingAndText() }
            } else {
                AdaptiveFrame(inset, footer = footer) {
                    LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        item { headingAndText() }
                        rows.invoke(this)
                    }
                }
            }
        }
    }
}
