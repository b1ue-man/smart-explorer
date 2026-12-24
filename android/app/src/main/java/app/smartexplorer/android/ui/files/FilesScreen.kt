package app.smartexplorer.android.ui.files

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.PermanentDrawerSheet
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.HingeInfo
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.window.core.layout.WindowSizeClass
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.Entry
import app.smartexplorer.android.core.TaskInfo
import app.smartexplorer.android.prefs.AppPrefs
import app.smartexplorer.android.system.Opener
import app.smartexplorer.android.ui.AppNav
import app.smartexplorer.android.ui.NavRequest
import app.smartexplorer.android.ui.common.compactHeader
import app.smartexplorer.android.ui.common.ErrorCard
import app.smartexplorer.android.ui.common.LoadingBar
import app.smartexplorer.android.ui.common.Snackbars
import app.smartexplorer.android.ui.common.rememberAllFilesAccess
import app.smartexplorer.android.ui.more.MoreRequests
import app.smartexplorer.android.ui.trash.TrashScreen
import app.smartexplorer.android.ui.viewer.MediaViewer
import app.smartexplorer.android.ui.viewer.TextViewRequest
import app.smartexplorer.android.ui.viewer.TextViewerHost
import kotlinx.coroutines.launch

/** Backends that exist only inside the app and never become favorites (api.md §2). */
private val INTERNAL_BACKENDS = setOf("zip", "trash")

/**
 * Tab "Dateien" (spec B F3–F11, C): places sidebar (permanent when both panes fit), one
 * or two panes with title bar, path bar, filter row and list, bottom bars for transfers, paste and
 * changed remote copies, (+) for new items. Handles `NavRequest.OpenLocation`/`ShowTransfers`.
 */
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
fun FilesScreen() {
    val vm: FilesViewModel = viewModel()
    val context = LocalContext.current
    val currentContext by rememberUpdatedState(context)
    val adaptiveInfo = currentWindowAdaptiveInfo()
    val wide = adaptiveInfo.windowSizeClass
        .isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_EXPANDED_LOWER_BOUND)
    val tasks by Core.tasks.collectAsStateWithLifecycle()
    val pending by AppNav.pending.collectAsStateWithLifecycle()
    val access = rememberAllFilesAccess()
    val seenAccess = remember { booleanArrayOf(access) }

    LaunchedEffect(wide) { vm.setPanes(if (wide) 2 else 1) }
    LaunchedEffect(pending) {
        when (val request = pending) {
            is NavRequest.OpenLocation -> {
                vm.openLocation(request.location)
                AppNav.consume(request)
            }
            NavRequest.ShowTransfers -> {
                vm.sheet = FilesSheet.Transfers
                AppNav.consume(request)
            }
            else -> Unit
        }
    }
    // Opening or sharing needs a visible activity (background starts are blocked): effects stay
    // buffered in the channel while the screen is stopped and run once it is started again.
    val lifecycleOwner = LocalLifecycleOwner.current
    LaunchedEffect(vm, lifecycleOwner) {
        lifecycleOwner.repeatOnLifecycle(Lifecycle.State.STARTED) {
            vm.effects.collect { perform(currentContext, it) }
        }
    }
    LaunchedEffect(access) {
        // Access granted or revoked in the system settings: places and lists change.
        if (access != seenAccess[0]) {
            seenAccess[0] = access
            vm.reloadRoots()
            vm.refreshAfterChange()
        }
    }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { vm.onResume() }

    Box(Modifier.fillMaxSize()) {
        when (vm.page) {
            FilesPage.Trash -> TrashScreen(onBack = {
                vm.page = FilesPage.Browser
                vm.refreshAfterChange()
            })
            FilesPage.FolderSearch -> FolderSearchPage(
                vm.search,
                onOpen = { vm.openLocation(it) },
                onBack = { vm.page = FilesPage.Browser },
            )
            // Back keeps a running search and its results; [Abbrechen] stops it.
            FilesPage.ContentSearch -> ContentSearchPage(
                vm.contentSearch,
                onOpenLine = { location, name, line, start, end ->
                    vm.openText(TextViewRequest(location, name, line, start, end))
                },
                onBack = { vm.page = FilesPage.Browser },
            )
            FilesPage.Browser -> FilesBrowser(vm, wide, tasks, access, adaptiveInfo.windowPosture.hingeList)
        }
    }
    FilesOverlays(vm, tasks)
    vm.viewer?.let { media ->
        MediaViewer(
            set = media,
            onClose = { vm.viewer = null },
            onOpenExternal = { entry, loaded, chooser ->
                // An already loaded copy goes straight to the other app; otherwise as "Öffnen".
                if (loaded != null) {
                    vm.emit(FilesEffect.Open(loaded.path, loaded.mime, chooser))
                } else {
                    vm.openFile(entry, media.local, chooser)
                }
            },
        )
    }
    if (vm.textViews.isNotEmpty()) {
        TextViewerHost(vm.textViews, onPush = { vm.openText(it) }, onPop = { vm.closeText() })
    }
}

@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
private fun FilesBrowser(
    vm: FilesViewModel,
    wide: Boolean,
    tasks: List<TaskInfo>,
    access: Boolean,
    hingeList: List<HingeInfo>,
) {
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val closeDrawer: () -> Unit = { scope.launch { drawerState.close() } }
    val places = PlacesCallbacks(
        onOpen = { root ->
            vm.openRoot(root)
            closeDrawer()
        },
        onFolderSearch = {
            vm.page = FilesPage.FolderSearch
            closeDrawer()
        },
        onRemoveFavorite = { vm.toggleFavorite(it.location) },
        onManageConnections = {
            MoreRequests.open(MoreRequests.Request.AddConnection)
            closeDrawer()
        },
        onRetry = {
            vm.reloadRoots()
            vm.start()
        },
    )
    val hinges = hingeList.filter { it.isSeparating }
    val density = LocalDensity.current
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    var origin by remember { mutableStateOf(Offset.Zero) }
    BoxWithConstraints(
        Modifier.fillMaxSize().safeDrawingPadding().onGloballyPositioned {
            origin = it.positionInWindow()
        },
    ) {
        // Hinge coordinates are in window pixels; rail, bars and cutouts are already consumed.
        val vertical = hinges.firstOrNull { it.isVertical }?.bounds?.let { bounds ->
            val left = (bounds.left - origin.x) / density.density
            val right = (bounds.right - origin.x) / density.density
            if (rtl) FileFold(maxWidth.value - right, maxWidth.value - left) else FileFold(left, right)
        }
        val horizontal = hinges.firstOrNull { !it.isVertical }?.bounds?.let { bounds ->
            FileFold((bounds.top - origin.y) / density.density, (bounds.bottom - origin.y) / density.density)
        }
        val plan = filePanePlan(wide, maxWidth.value, vertical)
        val heightPlan = fileHeightPlan(maxHeight.value, horizontal)
        val visible = visibleFilePanes(plan.sideBySide, vm.paneTabs, vm.activePane, vm::tab)
        val current = visible.activeTab?.listing?.location
        val showingPlaces = plan.permanentPlaces || drawerState.isOpen ||
            drawerState.isAnimationRunning || drawerState.targetValue == DrawerValue.Open
        val sensitive = visible.anySensitive { it.hasSensitiveContent() } ||
            (showingPlaces && vm.roots?.hasSensitivePlaces() == true)
        val compactHead = compactHeader(maxHeight.value.toInt(), WindowInsets.ime.getBottom(density) > 0)
        val drawerWidth = (plan.firstWidth?.dp ?: maxWidth).coerceAtMost(360.dp)
        val upper = heightPlan.toolsStart?.let { (it - heightPlan.gap).dp }
        val placesHeight = if (upper != null) Modifier.heightIn(max = upper) else Modifier
        LaunchedEffect(plan.permanentPlaces) {
            if (plan.permanentPlaces && drawerState.isOpen) drawerState.snapTo(DrawerValue.Closed)
        }
        ModalNavigationDrawer(
            modifier = Modifier.fillMaxSize().padding(
                start = plan.startPadding.dp, end = plan.endPadding.dp,
                top = heightPlan.top.dp, bottom = heightPlan.bottom.dp,
            ),
            drawerState = drawerState,
            gesturesEnabled = !plan.permanentPlaces && drawerState.isOpen,
            drawerContent = {
                if (!plan.permanentPlaces) {
                    ModalDrawerSheet(drawerState, placesHeight.width(drawerWidth)) {
                        PlacesPanel(vm.roots, vm.rootsError, current, places)
                    }
                } else {
                    // Distinct closed/open anchors even while the permanent panel is used.
                    Spacer(Modifier.width(1.dp))
                }
            },
        ) {
            Row(Modifier.fillMaxSize()) {
                if (plan.permanentPlaces) {
                    PermanentDrawerSheet(placesHeight.width(280.dp)) {
                        PlacesPanel(vm.roots, vm.rootsError, current, places)
                    }
                }
                Box(Modifier.weight(1f).fillMaxHeight()) {
                    BrowserBody(
                        vm, visible, plan, heightPlan, tasks, access, sensitive, compactHead,
                        onMenu = if (plan.permanentPlaces) null else ({ scope.launch { drawerState.open() }; Unit }),
                        backEnabled = plan.permanentPlaces || !drawerState.isOpen,
                    )
                }
            }
        }
    }
}

@Composable
private fun BrowserBody(
    vm: FilesViewModel,
    visible: VisibleFilePanes<BrowserTab>,
    plan: FilePanePlan,
    heightPlan: FileHeightPlan,
    tasks: List<TaskInfo>,
    access: Boolean,
    sensitive: Boolean,
    compactHead: Boolean,
    onMenu: (() -> Unit)?,
    backEnabled: Boolean,
) {
    val compact by AppPrefs.compact.collectAsStateWithLifecycle()
    val thumbnails by AppPrefs.thumbnails.collectAsStateWithLifecycle()
    BrowserFooter(
        vm, tasks, visible.activeTab, access, compact, sensitive, plan, heightPlan, backEnabled,
        head = { browsing ->
            if (plan.switchable) {
                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
                    repeat(2) { index ->
                        TextButton(
                            onClick = { vm.activatePane(index) },
                            enabled = vm.paneTab(index) != null,
                            modifier = Modifier.semantics { selected = index == visible.activePane },
                        ) { Text("Bereich ${index + 1}") }
                    }
                }
            }
            PaneBand(vm, visible, plan) { pane, tab ->
                PaneHeader(vm, pane, tab, compactHead, onMenu, backEnabled && browsing)
            }
        },
        summary = {
            PaneBand(vm, visible, plan) { _, tab -> PaneSummary(vm, tab, tasks) }
        },
    ) {
        if (visible.panes.none { it.tab != null }) {
            StartState(vm, Modifier)
        } else {
            PaneBand(vm, visible, plan, fill = true) { _, tab ->
                PaneList(vm, tab, compact, thumbnails)
            }
        }
    }
}

/** Before the first tab exists: start indicator or the reason it failed. */
@Composable
private fun StartState(vm: FilesViewModel, modifier: Modifier) {
    Column(modifier.fillMaxSize().statusBarsPadding()) {
        val error = vm.rootsError
        if (error == null) {
            LoadingBar(loading = true)
        } else {
            ErrorCard(error, modifier = Modifier.padding(16.dp), title = "Speicherorte nicht verfügbar", actionLabel = "Erneut", onAction = { vm.start() })
        }
    }
}

@Composable
private fun PaneHeader(
    vm: FilesViewModel,
    pane: Int,
    tab: BrowserTab,
    compactHead: Boolean,
    onMenu: (() -> Unit)?,
    backEnabled: Boolean,
) {
    val isActive = pane == vm.activePane
    val listing = tab.listing
    val selectionMode = tab.selection.isNotEmpty()
    val local = tab.scan?.local ?: (listing?.isLocal == true)
    val readOnly = listing?.readOnly ?: true
    val internal = listing != null && listing.backend in INTERNAL_BACKENDS

    // The tab outlives this activity: a hidden tab must not keep the old layout tree alive.
    DisposableEffect(tab) { onDispose { tab.detachList() } }
    BackHandler(enabled = backEnabled && isActive && (selectionMode || tab.canGoBack)) {
        if (selectionMode) tab.selection.clear() else tab.goBack()
    }

    val openPlaces: (() -> Unit)? = onMenu?.let { open -> { vm.activatePane(pane); open() } }
    Column(Modifier.fillMaxWidth()) {
        if (selectionMode) {
            val entries = tab.selection.values.toList()
            SelectionTopBar(
                count = entries.size,
                onMenu = openPlaces,
                canModify = !readOnly,
                canCut = !readOnly && local,
                canRename = !readOnly && entries.size == 1,
                canExtract = entries.size == 1 && isZip(entries.first()),
                canFavorite = !internal && entries.all { it.isDir },
                onClear = { tab.selection.clear() },
                onSelectAll = { vm.selectAll(tab) },
                onInvert = { invertSelection(tab) },
                onAction = { vm.onEntryAction(tab, it, entries, local) },
            )
        } else {
            FilesTopBar(
                title = titleOf(tab),
                location = listing?.location,
                showMenuButton = openPlaces != null,
                compactHeader = compactHead,
                onMenu = openPlaces ?: {},
                filterOpen = tab.filter.open,
                onToggleFilter = { if (tab.filter.open) tab.closeFilter() else tab.filter.open = true },
                tabCount = vm.tabs.size,
                onTabs = { vm.sheet = FilesSheet.Tabs },
                canForward = tab.canGoForward,
                canFavorite = listing != null && !internal,
                onAction = { vm.onFolderAction(tab, it) },
            )
        }
        if (listing?.readOnly == true) {
            Text("Nur lesen", style = MaterialTheme.typography.labelLarge, modifier = Modifier.padding(horizontal = 12.dp))
        }
        CrumbBar(listing?.crumbs.orEmpty(), onOpen = { tab.open(it) })
        if (tab.filter.open) FilterBar(tab, onOpenSheet = { vm.sheet = FilesSheet.Filter(tab.id) })
        LoadingBar(tab.loading && !tab.refreshing)
    }
}

@Composable
private fun PaneList(vm: FilesViewModel, tab: BrowserTab, compact: Boolean, thumbnails: Boolean) {
    val callbacks = remember(tab) {
        ListCallbacks(
            onOpen = { entry, isLocal -> vm.openEntry(tab, entry, isLocal) },
            onAction = { action, entry, isLocal -> vm.onEntryAction(tab, action, listOf(entry), isLocal) },
            onCreateFolder = { vm.requestCreate(tab, folder = true) },
            onResetFilter = { tab.closeFilter() },
            onPlaceSettings = { MoreRequests.open(MoreRequests.Request.Connections) },
        )
    }
    FileListArea(tab, compact, thumbnails, callbacks)
}

@Composable
private fun PaneSummary(vm: FilesViewModel, tab: BrowserTab, tasks: List<TaskInfo>) {
    val scope = rememberCoroutineScope()
    ListFooter(
        tab,
        tasks,
        onStop = {
            scope.launch {
                try {
                    tab.scan?.cancelScan()
                } catch (e: CoreException) {
                    Snackbars.show("Scan ließ sich nicht stoppen: ${e.message ?: e.kind}")
                }
            }
        },
        onIssues = { vm.showScanIssues(it, tab.scan?.root) },
    )
}

/** Title = place; ZIP contents are marked read-only (spec F10). */
private fun titleOf(tab: BrowserTab): String {
    val listing = tab.listing ?: return tab.location
    val title = listing.title.ifBlank { listing.location }
    return if (listing.backend == "zip" && !title.contains("nur lesen")) "$title (nur lesen)" else title
}

private fun FilesViewModel.onEntryAction(tab: BrowserTab, action: EntryAction, entries: List<Entry>, local: Boolean) {
    when (action) {
        EntryAction.View -> entries.singleOrNull()?.let { openText(TextViewRequest(it.location, it.name)) }
        EntryAction.OpenWith -> entries.singleOrNull()?.let { openFile(it, local, chooser = true) }
        EntryAction.Share -> share(entries)
        EntryAction.Copy -> copyToClip(tab, entries, move = false)
        EntryAction.Cut -> copyToClip(tab, entries, move = true)
        EntryAction.CopyTo -> requestTransferTo(tab, entries, move = false)
        EntryAction.MoveTo -> requestTransferTo(tab, entries, move = true)
        EntryAction.Rename -> entries.singleOrNull()?.let { requestRename(tab, it) }
        EntryAction.Delete -> requestDelete(tab, entries)
        EntryAction.Properties -> showProperties(entries, tab.scan)
        EntryAction.Extract -> entries.singleOrNull()?.let { requestExtract(tab, it) }
        EntryAction.CopyPath -> copyPaths(entries.map { it.location })
        EntryAction.Favorite -> addFavorites(tab, entries)
    }
}

private fun FilesViewModel.onFolderAction(tab: BrowserTab, action: FolderAction) {
    val location = tab.listing?.location
    when (action) {
        FolderAction.ViewOptions -> sheet = FilesSheet.ViewOptions
        FolderAction.FolderSearch -> page = FilesPage.FolderSearch
        FolderAction.ContentSearch -> location?.let {
            contentSearch.openAt(it)
            page = FilesPage.ContentSearch
        }
        FolderAction.NewTab -> newTab(null)
        FolderAction.Forward -> tab.goForward()
        FolderAction.Mirror -> location?.let { sheet = FilesSheet.Mirror(it) }
        FolderAction.Analyze -> location?.let { MoreRequests.open(MoreRequests.Request.Analyze(it)) }
        FolderAction.Favorite -> location?.let { toggleFavorite(it) }
        FolderAction.CopyPath -> location?.let { copyPaths(listOf(it)) }
        FolderAction.Properties -> showFolderProperties(tab)
    }
}

/** Runs an action that needs the current activity (open, share, clipboard). */
private fun perform(context: Context, effect: FilesEffect) {
    when (effect) {
        is FilesEffect.Open -> when (Opener.open(context, effect.localPath, effect.mime, effect.chooser)) {
            Opener.Outcome.Started -> Unit
            Opener.Outcome.NoApp -> Snackbars.show("Keine App für diesen Dateityp")
            Opener.Outcome.NotShareable -> Snackbars.show("Diese Datei kann nicht an andere Apps übergeben werden.")
        }
        is FilesEffect.Share -> when (Opener.share(context, effect.paths)) {
            Opener.Outcome.Started -> if (effect.skippedFolders > 0) Snackbars.show("Ordner ausgelassen: ${effect.skippedFolders}")
            Opener.Outcome.NoApp -> Snackbars.show("Keine App zum Teilen gefunden")
            Opener.Outcome.NotShareable -> Snackbars.show("Diese Dateien können nicht geteilt werden.")
        }
        is FilesEffect.CopyText -> {
            if (Opener.copyText(context, effect.label, effect.text)) {
                Snackbars.show("${effect.label} kopiert")
            } else {
                Snackbars.show("Zwischenablage nicht verfügbar")
            }
        }
    }
}
