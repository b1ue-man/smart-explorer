// material3 1.4.0: SegmentedButton may still be experimental (docs/refs/compose-material3.md §0, §14).
@file:OptIn(ExperimentalMaterial3Api::class)

package app.smartexplorer.android.ui.settings

import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.smartexplorer.android.ui.AppNav
import app.smartexplorer.android.ui.MainTab
import app.smartexplorer.android.ui.NavRequest
import app.smartexplorer.android.ui.more.MoreRequests
import app.smartexplorer.android.ui.share.ShareScreen
import app.smartexplorer.android.ui.vaults.VaultsHost
import app.smartexplorer.android.R
import app.smartexplorer.android.prefs.AppPrefs
import app.smartexplorer.android.system.Permissions
import app.smartexplorer.android.ui.common.Format
import app.smartexplorer.android.ui.common.SeIcon
import app.smartexplorer.android.ui.common.Snackbars
import app.smartexplorer.android.ui.common.rememberAllFilesAccess
import app.smartexplorer.android.ui.connections.GoogleDriveSection
import app.smartexplorer.android.ui.more.HintLine
import app.smartexplorer.android.ui.more.SectionHeader
import app.smartexplorer.android.ui.more.SubPageScaffold
import app.smartexplorer.android.ui.more.ToggleSetting
import kotlinx.coroutines.flow.first

/** Section to scroll to when the settings open (notification targets). */
enum class SettingsFocus { Background, Launcher, Updates }

/** Sections in display order (spec F21); the index is the lazy-list item index. */
private enum class SettingsItem { Appearance, FileList, Languages, Background, Drive, Documents, Storage, Launcher, Updates, ErrorLog, About }

private val THEMES = listOf("system" to "System", "light" to "Hell", "dark" to "Dunkel")

/**
 * "Mehr → Einstellungen" (spec F21): Darstellung · Dateiliste · Hintergrund · Share-Server ·
 * Google Drive · Ordner für Apps bereitstellen · Speicherzugriff · Startbildschirm · Updates · Fehlerprotokoll · Über. [focus] scrolls to a section
 * once and is then reported via [onFocusHandled].
 */
@Composable
fun SettingsScreen(
    focus: SettingsFocus?,
    onFocusHandled: () -> Unit,
    onBack: () -> Unit,
    onOpenErrorLog: (() -> Unit)? = null,
    onOpenAbout: (() -> Unit)? = null,
    focusRevision: Long = 0L,
    receiveDeviceLinks: Boolean = true,
) {
    val listState = rememberLazyListState()
    val window = LocalWindowInfo.current
    val imports = rememberLanguagePackImport()
    var destination by rememberSaveable {
        mutableStateOf(focus?.let { SettingsDestination.forFocus(it) } ?: SettingsDestination())
    }
    val select: (SettingsArea) -> Unit = { destination = SettingsDestination(it) }
    val back: () -> Unit = { destination = destination.back() }
    // Register before the child, so About's own licenses handler wins.
    BackHandler(enabled = destination.detail != null, onBack = back)
    if (receiveDeviceLinks) {
        val pending by AppNav.pending.collectAsStateWithLifecycle()
        LaunchedEffect(pending) {
            if (pending == AppNav.pending.value) deviceSettingsAreaFor(pending)?.let(select)
        }
        LaunchedEffect(Unit) {
            AppNav.requests.collect { request ->
                if (request == AppNav.pending.value) deviceSettingsAreaFor(request)?.let(select)
            }
        }
    }
    LaunchedEffect(focus, focusRevision) {
        if (focus != null) destination = SettingsDestination.forFocus(focus)
    }
    val area = destination.area
    when {
        destination.languagesOpen -> {
            LanguagePacksScreen(imports, onBack = back)
            return
        }
        destination.detail == SettingsDetail.About -> {
            AboutScreen(onBack = back)
            return
        }
        destination.detail == SettingsDetail.ErrorLog -> {
            ErrorLogScreen(onBack = back)
            return
        }
        area.isShare -> {
            ShareScreen(settingsArea = area, onSettingsAreaChange = select, onBack = onBack, receiveDeviceLinks = receiveDeviceLinks)
            return
        }
        area == SettingsArea.Vaults -> {
            VaultsHost(onBack = back, compareJob = null, onCompareOpened = {})
            return
        }
    }
    val sections = when (area) {
        SettingsArea.Appearance -> listOf(SettingsItem.Appearance, SettingsItem.FileList, SettingsItem.Languages)
        SettingsArea.Connections -> listOf(SettingsItem.Drive)
        SettingsArea.Drives -> listOf(SettingsItem.Documents)
        SettingsArea.Integration -> listOf(SettingsItem.Launcher)
        SettingsArea.Updates -> listOf(SettingsItem.Updates)
        SettingsArea.Background -> listOf(SettingsItem.Background)
        SettingsArea.Diagnostics -> listOf(SettingsItem.Storage, SettingsItem.ErrorLog, SettingsItem.About)
        else -> emptyList()
    }
    LaunchedEffect(focus, focusRevision, area, listState, window) {
        val target = when (focus ?: return@LaunchedEffect) {
            SettingsFocus.Background -> SettingsItem.Background
            SettingsFocus.Launcher -> SettingsItem.Launcher
            SettingsFocus.Updates -> SettingsItem.Updates
        }
        val index = sections.indexOf(target)
        if (index < 0) return@LaunchedEffect
        listState.scrollToItem(index + 1) // selector is item zero
        snapshotFlow {
            val layout = listState.layoutInfo
            window.isWindowFocused && !listState.isScrollInProgress && layout.visibleItemsInfo.any {
                it.key == target.name && it.size > 0 && it.offset < layout.viewportEndOffset &&
                    it.offset + it.size > layout.viewportStartOffset
            }
        }.first { it }
        onFocusHandled()
    }
    SubPageScaffold(title = "Einstellungen", onBack = onBack) { padding ->
        LazyColumn(Modifier.fillMaxSize().padding(padding).imePadding(), state = listState) {
            item(key = "settings-area") {
                SettingsAreaSelector(area, select)
                if (area == SettingsArea.Connections) {
                    LinkRow("Gespeicherte Verbindungen", CONNECTIONS_SUMMARY, R.drawable.ic_cloud) {
                        MoreRequests.open(MoreRequests.Request.Connections)
                    }
                }
                if (area == SettingsArea.Sync) {
                    LinkRow("Sync-Setups", "Ordnerpaare, Zeitpläne und laufende Synchronisationen", R.drawable.ic_sync) {
                        AppNav.send(NavRequest.SelectTab(MainTab.Sync))
                    }
                }
            }
            sections.forEach { section ->
                item(key = section.name) {
                    Column {
                        when (section) {
                            SettingsItem.Appearance -> AppearanceSettings()
                            SettingsItem.FileList -> FileListSettings()
                            SettingsItem.Languages -> LinkRow(
                                "Sprachpakete",
                                "Farbige Hervorhebung der Textansicht (.sublime-syntax)",
                                R.drawable.ic_text,
                            ) { destination = destination.copy(detail = SettingsDetail.Languages) }
                            SettingsItem.Background -> {
                                SectionHeader("Hintergrund")
                                BackgroundSettingsSection(Modifier.padding(horizontal = 16.dp))
                            }
                            SettingsItem.Drive -> {
                                SectionHeader("Google Drive")
                                GoogleDriveSection(Modifier.padding(horizontal = 16.dp))
                            }
                            // DRV-M8: the documents provider for other apps.
                            SettingsItem.Documents -> DocumentsProviderSection()
                            SettingsItem.Storage -> {
                                StorageAccessSettings()
                                HashCacheClearSettings()
                            }
                            // DSK-M9: the se launcher (U35-13).
                            SettingsItem.Launcher -> LauncherSettings()
                            SettingsItem.Updates -> UpdateSettings()
                            SettingsItem.ErrorLog -> LinkRow("Fehlerprotokoll", "App-Fehler und Absturzprotokoll", R.drawable.ic_warning) {
                                if (onOpenErrorLog != null) onOpenErrorLog() else destination = destination.copy(detail = SettingsDetail.ErrorLog)
                            }
                            SettingsItem.About -> LinkRow("Über", "Version, Lizenz, Grenzen", R.drawable.ic_info) {
                                if (onOpenAbout != null) onOpenAbout() else destination = destination.copy(detail = SettingsDetail.About)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AppearanceSettings() {
    val theme by AppPrefs.theme.collectAsStateWithLifecycle()
    SectionHeader("Darstellung")
    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
        THEMES.forEachIndexed { index, (value, label) ->
            SegmentedButton(
                selected = theme == value,
                onClick = { AppPrefs.setTheme(value) },
                shape = SegmentedButtonDefaults.itemShape(index = index, count = THEMES.size),
                label = { Text(label) },
            )
        }
    }
}

@Composable
private fun FileListSettings() {
    val showHidden by AppPrefs.showHidden.collectAsStateWithLifecycle()
    val dirsFirst by AppPrefs.dirsFirst.collectAsStateWithLifecycle()
    val compact by AppPrefs.compact.collectAsStateWithLifecycle()
    val thumbnails by AppPrefs.thumbnails.collectAsStateWithLifecycle()
    val mediaViewer by AppPrefs.mediaViewer.collectAsStateWithLifecycle()
    SectionHeader("Dateiliste")
    ToggleSetting("Versteckte Dateien zeigen", showHidden, AppPrefs::setShowHidden)
    ToggleSetting("Ordner zuerst", dirsFirst, AppPrefs::setDirsFirst)
    ToggleSetting("Kompakte Zeilen", compact, AppPrefs::setCompact)
    ToggleSetting("Bildvorschau", thumbnails, AppPrefs::setThumbnails)
    ToggleSetting("Medien im eigenen Betrachter öffnen", mediaViewer, AppPrefs::setMediaViewer)
    HintLine(
        if (mediaViewer) {
            "Wischen oder ←/→ blättert durch die Bilder und Videos (bzw. Audiodateien) der Liste."
        } else {
            "Bilder, Videos und Audio öffnen direkt in einer anderen App (ohne Weiterblättern)."
        },
    )
}

@Composable
private fun StorageAccessSettings() {
    val context = LocalContext.current
    val granted = rememberAllFilesAccess()
    SectionHeader("Speicherzugriff")
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            if (granted) "Zugriff auf alle Dateien: erlaubt" else "Zugriff auf alle Dateien: nicht erlaubt",
            style = MaterialTheme.typography.bodyLarge,
            modifier = Modifier.weight(1f),
        )
        if (!granted) {
            OutlinedButton(onClick = {
                if (!Permissions.openAllFilesAccessSettings(context)) {
                    Snackbars.show("Einstellung nicht verfügbar – bitte in den App-Einstellungen erlauben.")
                }
            }) { Text("Erlauben") }
        }
    }
    if (!granted) HintLine("Ohne diesen Zugriff sind nur App-Ordner sichtbar; SD-Karte und USB bleiben verborgen.")
}

@Composable
private fun UpdateSettings() {
    val auto by AppPrefs.autoUpdateCheck.collectAsStateWithLifecycle()
    val last by AppPrefs.lastUpdateCheckMs.collectAsStateWithLifecycle()
    SectionHeader("Updates")
    UpdateCard(Modifier.padding(horizontal = 16.dp))
    ToggleSetting("Automatisch aktualisieren", auto, AppPrefs::setAutoUpdateCheck)
    HintLine("Prüft stündlich; Android installiert ohne Rückfrage, wenn „Unbekannte Apps installieren“ erlaubt ist.")
    HintLine(if (last > 0) "Zuletzt geprüft: ${Format.dateTime(last)}" else "Noch nicht geprüft")
}

@Composable
private fun LinkRow(title: String, subtitle: String, @DrawableRes icon: Int, onClick: () -> Unit) {
    ListItem(
        headlineContent = { Text(title) },
        supportingContent = { Text(subtitle) },
        leadingContent = { SeIcon(icon, contentDescription = null) },
        trailingContent = { SeIcon(R.drawable.ic_chevron_right, contentDescription = null) },
        modifier = Modifier.clickable(onClick = onClick),
    )
}
