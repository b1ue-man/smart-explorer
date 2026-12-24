package app.smartexplorer.android.ui.files

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.R
import app.smartexplorer.android.api.FilesApi
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.Crumb
import app.smartexplorer.android.ui.common.SeIcon

/** Actions on entries, shared by the row menu and the selection bar (spec C). */
internal enum class EntryAction { View, OpenWith, Share, Copy, Cut, CopyTo, MoveTo, Rename, Delete, Properties, Extract, CopyPath, Favorite }

/** Menu "⋮" of the title bar (spec C: 9 entries in groups). */
internal enum class FolderAction { ViewOptions, FolderSearch, ContentSearch, NewTab, Forward, Mirror, Analyze, Favorite, CopyPath, Properties }

/** Title bar: ☰ · place · 🔍 · [tabs] · ⋮. */
@Composable
internal fun FilesTopBar(
    title: String,
    location: String?,
    showMenuButton: Boolean,
    compactHeader: Boolean,
    onMenu: () -> Unit,
    filterOpen: Boolean,
    onToggleFilter: () -> Unit,
    tabCount: Int,
    onTabs: () -> Unit,
    canForward: Boolean,
    canFavorite: Boolean,
    onAction: (FolderAction) -> Unit,
) {
    var menu by remember { mutableStateOf(false) }
    // Label of the favorite entry; unknown (null) until checked when the menu opens.
    val favorite by produceState<Boolean?>(null, menu, location) {
        value = if (menu && location != null && canFavorite) {
            try {
                FilesApi.isFavorite(location)
            } catch (e: CoreException) {
                // The toggle itself reports any error; the label just stays neutral.
                null
            }
        } else {
            null
        }
    }
    Row(
        Modifier.fillMaxWidth().heightIn(min = if (compactHeader) 48.dp else 64.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (showMenuButton) PlacesButton(onMenu)
        Text(
            title,
            style = MaterialTheme.typography.titleLarge,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(horizontal = 8.dp),
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onToggleFilter) {
                SeIcon(
                    if (filterOpen) R.drawable.ic_close else R.drawable.ic_search,
                    contentDescription = if (filterOpen) "Filter schließen" else "Filtern",
                )
            }
            TabsButton(tabCount, onTabs)
            Box {
                IconButton(onClick = { menu = true }) { SeIcon(R.drawable.ic_more_vert, contentDescription = "Menü") }
                DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    MenuEntry("Ansicht…", enabled = true) { menu = false; onAction(FolderAction.ViewOptions) }
                    MenuEntry("Ordner suchen", enabled = true) { menu = false; onAction(FolderAction.FolderSearch) }
                    MenuEntry("In Dateien suchen", enabled = location != null) { menu = false; onAction(FolderAction.ContentSearch) }
                    HorizontalDivider()
                    MenuEntry("Neuer Tab", enabled = true) { menu = false; onAction(FolderAction.NewTab) }
                    MenuEntry("Vor", enabled = canForward) { menu = false; onAction(FolderAction.Forward) }
                    HorizontalDivider()
                    MenuEntry("Spiegeln nach…", enabled = canFavorite && location != null) { menu = false; onAction(FolderAction.Mirror) }
                    MenuEntry("Analysieren", enabled = canFavorite && location != null) { menu = false; onAction(FolderAction.Analyze) }
                    HorizontalDivider()
                    MenuEntry(
                        if (favorite == true) "Aus Favoriten entfernen" else "Zu Favoriten",
                        enabled = canFavorite && location != null,
                    ) { menu = false; onAction(FolderAction.Favorite) }
                    MenuEntry("Pfad kopieren", enabled = location != null) { menu = false; onAction(FolderAction.CopyPath) }
                    MenuEntry("Eigenschaften", enabled = location != null) { menu = false; onAction(FolderAction.Properties) }
                }
            }
        }
    }
}

@Composable
private fun PlacesButton(onMenu: () -> Unit) {
    IconButton(onClick = onMenu, modifier = Modifier.size(48.dp)) {
        SeIcon(R.drawable.ic_menu, contentDescription = "Orte")
    }
}

internal fun scrollSelectionActions(freeWidth: Float): Boolean = freeWidth < 6 * 48

/** Title bar in selection mode: ✕ · "n ausgewählt" · ⧉ · ✂ · 🗑 · ⤴ · ⋮ (spec C). */
@Composable
internal fun SelectionTopBar(
    count: Int,
    onMenu: (() -> Unit)?,
    canModify: Boolean,
    canCut: Boolean,
    canRename: Boolean,
    canExtract: Boolean,
    canFavorite: Boolean,
    onClear: () -> Unit,
    onSelectAll: () -> Unit,
    onInvert: () -> Unit,
    onAction: (EntryAction) -> Unit,
) {
    var menu by remember { mutableStateOf(false) }
    val label = "$count ausgewählt"
    val style = MaterialTheme.typography.titleMedium
    val labelWidth = rememberTextMeasurer().measure(label, style = style, maxLines = 1).size.width
    Surface(color = MaterialTheme.colorScheme.secondaryContainer) {
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val scroll = scrollSelectionActions(maxWidth.value)
            val inline = constraints.maxWidth >= labelWidth + with(LocalDensity.current) {
                (288.dp + 16.dp + if (onMenu != null) 48.dp else 0.dp).roundToPx()
            }
            Column {
                if (!inline) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (onMenu != null) PlacesButton(onMenu)
                        Text(label, style = style, modifier = Modifier.padding(horizontal = 8.dp))
                    }
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    if (inline && onMenu != null) PlacesButton(onMenu)
                    IconButton(onClick = onClear, modifier = Modifier.size(48.dp)) {
                        SeIcon(R.drawable.ic_close, contentDescription = "Auswahl aufheben")
                    }
                    if (inline) Text(label, style = style, modifier = Modifier.weight(1f).padding(horizontal = 8.dp))
                    val center = if (inline) Modifier else Modifier.weight(1f)
                    Row(if (scroll) center.horizontalScroll(rememberScrollState()) else center) {
                        IconButton(modifier = Modifier.size(48.dp), onClick = { onAction(EntryAction.Copy) }) { SeIcon(R.drawable.ic_copy, contentDescription = "Kopieren") }
                        IconButton(modifier = Modifier.size(48.dp), onClick = { onAction(EntryAction.Cut) }, enabled = canCut) {
                            SeIcon(R.drawable.ic_cut, contentDescription = "Ausschneiden")
                        }
                        IconButton(modifier = Modifier.size(48.dp), onClick = { onAction(EntryAction.Delete) }, enabled = canModify) {
                            SeIcon(R.drawable.ic_delete, contentDescription = "Löschen")
                        }
                        IconButton(modifier = Modifier.size(48.dp), onClick = { onAction(EntryAction.Share) }) { SeIcon(R.drawable.ic_share, contentDescription = "Teilen") }
                    }
                    Box {
                        IconButton(modifier = Modifier.size(48.dp), onClick = { menu = true }) { SeIcon(R.drawable.ic_more_vert, contentDescription = "Weitere Aktionen") }
                        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                            MenuEntry("Alle auswählen", enabled = true) { menu = false; onSelectAll() }
                            MenuEntry("Auswahl umkehren", enabled = true) { menu = false; onInvert() }
                            HorizontalDivider()
                            MenuEntry("Umbenennen", enabled = canRename) { menu = false; onAction(EntryAction.Rename) }
                            MenuEntry("Kopieren nach…", enabled = true) { menu = false; onAction(EntryAction.CopyTo) }
                            MenuEntry("Verschieben nach…", enabled = canCut) { menu = false; onAction(EntryAction.MoveTo) }
                            if (canExtract) MenuEntry("Entpacken", enabled = true) { menu = false; onAction(EntryAction.Extract) }
                            HorizontalDivider()
                            MenuEntry("Pfad kopieren", enabled = true) { menu = false; onAction(EntryAction.CopyPath) }
                            MenuEntry("Eigenschaften", enabled = true) { menu = false; onAction(EntryAction.Properties) }
                            MenuEntry("Zu Favoriten", enabled = canFavorite) { menu = false; onAction(EntryAction.Favorite) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun MenuEntry(label: String, enabled: Boolean, onClick: () -> Unit) {
    DropdownMenuItem(text = { Text(label) }, onClick = onClick, enabled = enabled)
}

/** Tab switcher button showing the number of tabs (spec C "[2]"). */
@Composable
private fun TabsButton(count: Int, onClick: () -> Unit) {
    IconButton(onClick = onClick, modifier = Modifier.semantics { contentDescription = "Tabs: $count" }) {
        Surface(
            shape = RoundedCornerShape(4.dp),
            border = BorderStroke(1.5.dp, LocalContentColor.current),
            color = Color.Transparent,
        ) {
            Text(
                count.toString(),
                style = MaterialTheme.typography.labelMedium,
                textAlign = TextAlign.Center,
                modifier = Modifier.defaultMinSize(minWidth = 20.dp).padding(horizontal = 4.dp, vertical = 1.dp),
            )
        }
    }
}

/**
 * Path bar (spec F3): horizontally scrollable, every segment tappable, last segment bold; scrolls
 * to the end whenever the path changes.
 */
@Composable
internal fun CrumbBar(crumbs: List<Crumb>, onOpen: (String) -> Unit, modifier: Modifier = Modifier) {
    if (crumbs.isEmpty()) return
    val scroll = rememberScrollState()
    LaunchedEffect(crumbs) { snapshotFlow { scroll.maxValue }.collect { scroll.scrollTo(it) } }
    Row(
        modifier = modifier.fillMaxWidth().horizontalScroll(scroll).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        crumbs.forEachIndexed { index, crumb ->
            val last = index == crumbs.lastIndex
            if (index > 0) {
                Text("›", color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(horizontal = 2.dp))
            }
            Text(
                crumb.label,
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = if (last) FontWeight.Bold else null,
                color = if (last) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.primary,
                maxLines = 1,
                modifier = Modifier
                    .clickable(enabled = !last) { onOpen(crumb.location) }
                    .sizeIn(minWidth = 48.dp, minHeight = 48.dp)
                    .padding(horizontal = 6.dp, vertical = 10.dp),
            )
        }
    }
}
