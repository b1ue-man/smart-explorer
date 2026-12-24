package app.smartexplorer.android.ui

import android.app.Application
import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfo
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.window.core.layout.WindowSizeClass
import app.smartexplorer.android.ui.common.AdaptiveWidth
import app.smartexplorer.android.ui.common.isLowHeight
import app.smartexplorer.android.ui.share.ShareViewModel
import app.smartexplorer.android.ui.share.requestBadgeLabel
import app.smartexplorer.android.R
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreEvent
import app.smartexplorer.android.core.CoreState
import app.smartexplorer.android.prefs.AppPrefs
import app.smartexplorer.android.ui.common.AppSnackbarHost
import app.smartexplorer.android.ui.common.SeIcon
import app.smartexplorer.android.ui.common.Snackbars
import app.smartexplorer.android.ui.files.FilesScreen
import app.smartexplorer.android.ui.more.MoreRequests
import app.smartexplorer.android.ui.more.MoreScreen
import app.smartexplorer.android.ui.onboarding.OnboardingScreen
import app.smartexplorer.android.ui.onboarding.StartupErrorScreen
import app.smartexplorer.android.ui.onboarding.StartupScreen
import app.smartexplorer.android.ui.settings.SettingsScreen
import app.smartexplorer.android.ui.sync.SyncScreen
import kotlinx.coroutines.flow.onSubscription

/** Top level: setup page on first start, core start/failure, then the four main tabs. */
@Composable
fun AppRoot() {
    val snackbarHostState = remember { SnackbarHostState() }
    val onboardingDone by AppPrefs.onboardingDone.collectAsStateWithLifecycle()
    val coreState by Core.ready.collectAsStateWithLifecycle()
    val app = LocalContext.current.applicationContext as Application
    val state = coreState
    when {
        !onboardingDone -> WithSnackbars(snackbarHostState) {
            OnboardingScreen(onDone = { AppPrefs.setOnboardingDone(true) })
        }
        state is CoreState.Failed -> WithSnackbars(snackbarHostState) {
            StartupErrorScreen(state.message, onRetry = { Core.start(app) })
        }
        state == CoreState.Ready -> MainShell(snackbarHostState)
        else -> StartupScreen()
    }
}

@Composable
private fun WithSnackbars(hostState: SnackbarHostState, content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize()) {
        content()
        AppSnackbarHost(hostState, Modifier.align(Alignment.BottomCenter).navigationBarsPadding())
    }
}

private data class TabItem(val tab: MainTab, val label: String, @DrawableRes val icon: Int)

private val TABS = listOf(
    TabItem(MainTab.Files, "Dateien", R.drawable.ic_folder),
    TabItem(MainTab.Sync, "Sync", R.drawable.ic_sync),
    TabItem(MainTab.Share, "Einstellungen", R.drawable.ic_share),
    TabItem(MainTab.More, "Mehr", R.drawable.ic_more_vert),
)

@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
private fun MainShell(snackbarHostState: SnackbarHostState) {
    var tab by rememberSaveable { mutableStateOf(MainTab.Files) }
    // The activity owns the badge even outside Settings. Do not start share.watch or
    // load the status until ShareScreen itself opens.
    val share = viewModel { ShareViewModel(startImmediately = false) }
    val info = currentWindowAdaptiveInfo()
    val width = when {
        info.windowSizeClass.isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_EXPANDED_LOWER_BOUND) -> AdaptiveWidth.Expanded
        info.windowSizeClass.isWidthAtLeastBreakpoint(WindowSizeClass.WIDTH_DP_MEDIUM_LOWER_BOUND) -> AdaptiveWidth.Medium
        else -> AdaptiveWidth.Compact
    }

    LaunchedEffect(Unit) {
        // Flush only once subscribed, so queued requests reach this collector.
        AppNav.requests.onSubscription { AppNav.flushQueued() }.collect { request ->
            tab = AppNav.tabFor(request)
            if (request is NavRequest.SelectTab) AppNav.consume(request)
        }
    }
    LaunchedEffect(Unit) {
        Core.events.collect { event ->
            if (event is CoreEvent.Error) {
                Snackbars.show(event.message, "Details") { MoreRequests.open(MoreRequests.Request.ErrorLog) }
            } else if (event is CoreEvent.ShareRequest) {
                share.reportRequests(event.count)
            }
        }
    }
    BackHandler(enabled = tab != MainTab.Files) { tab = MainTab.Files }

    val density = LocalDensity.current
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val text = rememberTextMeasurer()
    val labelStyle = MaterialTheme.typography.labelMedium
    val slots = TABS.map { item ->
        val px = text.measure(item.label, style = labelStyle, softWrap = false).size.width
        with(density) { maxOf(64.dp, px.toDp() + 16.dp).value }
    }
    val hinges = info.windowPosture.hingeList.filter { it.isSeparating }
    var origin by remember { mutableStateOf(Offset.Zero) }
    val safe = WindowInsets.systemBars.union(WindowInsets.displayCutout)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val low = isLowHeight(maxHeight.value.toInt())
        BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(safe).onGloballyPositioned {
            origin = it.positionInWindow()
        }) {
            val vertical = hinges.firstOrNull { it.isVertical }?.bounds
            val horizontal = hinges.firstOrNull { !it.isVertical }?.bounds
            val startSide = vertical?.let {
                if (rtl) maxWidth.value - (it.right - origin.x) / density.density
                else (it.left - origin.x) / density.density
            }
            val endSide = vertical?.let {
                if (rtl) (it.left - origin.x) / density.density
                else maxWidth.value - (it.right - origin.x) / density.density
            }
            val bar = navigationSpan(maxWidth.value, startSide, endSide)
            val rail = navigationSpan(
                maxHeight.value,
                horizontal?.let { (it.top - origin.y) / density.density },
                horizontal?.let { maxHeight.value - (it.bottom - origin.y) / density.density },
            )
            val plan = navigationPlan(width, low, maxWidth.value, slots, tab == MainTab.Files, startSide, bar.size)
            val badge = share.requests.unseenCount
            val select: (MainTab) -> Unit = { tab = it }
            Scaffold(
                bottomBar = {
                    if (!plan.rail) {
                        NavigationTargets(
                            Modifier.padding(start = bar.start.dp, end = bar.end.dp).fillMaxWidth(),
                            plan, tab, badge, select,
                        )
                    }
                },
                snackbarHost = { AppSnackbarHost(snackbarHostState) },
                contentWindowInsets = WindowInsets(0, 0, 0, 0),
            ) { innerPadding ->
                // Compose consumes the outer safe area, then the actual measured bar. The IME
                // can only claim the remaining distance. Files measures after the optional rail.
                Row(Modifier.fillMaxSize().padding(innerPadding).consumeWindowInsets(innerPadding).imePadding()) {
                    if (plan.rail) {
                        NavigationTargets(
                            Modifier.padding(top = rail.start.dp, bottom = rail.end.dp)
                                .width(plan.slotWidth.dp).fillMaxHeight(),
                            plan, tab, badge, select,
                        )
                    }
                    Box(Modifier.weight(1f).fillMaxHeight()) {
                        when (tab) {
                            MainTab.Files -> FilesScreen()
                            MainTab.Sync -> SyncScreen()
                            MainTab.Share -> DeviceSettingsRoot { tab = MainTab.Files }
                            MainTab.More -> MoreScreen()
                        }
                    }
                }
            }
        }
    }
}

internal data class NavigationSpan(val start: Float, val end: Float, val size: Float)

/** Keep the scroll axis of the navigation on a single side of a separating hinge. */
internal fun navigationSpan(size: Float, before: Float?, after: Float?): NavigationSpan {
    if (before == null || after == null || before >= size || after >= size) return NavigationSpan(0f, 0f, size)
    val first = before.coerceAtLeast(0f)
    val second = after.coerceAtLeast(0f)
    return if (first >= second) NavigationSpan(0f, size - first, first)
    else NavigationSpan(size - second, 0f, second)
}

internal data class NavigationPlan(
    val rail: Boolean, val slotWidth: Float, val scrollBar: Boolean, val barSlots: List<Float>,
)

internal fun navigationPlan(
    width: AdaptiveWidth,
    low: Boolean,
    available: Float,
    slots: List<Float>,
    files: Boolean,
    startSide: Float? = null,
    barWidth: Float = available,
): NavigationPlan {
    val slot = maxOf(80f, slots.maxOrNull() ?: 0f)
    val split = files && width == AdaptiveWidth.Expanded
    val preferred = width == AdaptiveWidth.Expanded || width == AdaptiveWidth.Medium && low
    val fits = available - slot >= (if (split) 641f else 320f)
    val clearsFold = startSide == null || startSide - slot >= (if (split) 320f else 0f)
    val slack = barWidth - slots.sum()
    val barSlots = slots.map { it + slack.coerceAtLeast(0f) / slots.size }
    return NavigationPlan(preferred && fits && clearsFold, slot, slack < 0f, barSlots)
}

@Composable
private fun NavigationTargets(
    modifier: Modifier,
    plan: NavigationPlan,
    selected: MainTab,
    badge: Int,
    select: (MainTab) -> Unit,
) {
    val state = rememberLazyListState()
    val index = TABS.indexOfFirst { it.tab == selected }
    val density = LocalDensity.current
    val length = if (plan.rail) state.layoutInfo.viewportSize.height else state.layoutInfo.viewportSize.width
    LaunchedEffect(selected, plan, length, density) {
        if (plan.rail || plan.scrollBar) {
            val visible = state.layoutInfo.visibleItemsInfo.firstOrNull { it.index == index }
            if (visible == null || visible.offset < 0 || visible.offset + visible.size > length) {
                state.scrollToItem(index)
            }
        }
    }
    Surface(modifier.selectableGroup(), color = MaterialTheme.colorScheme.surfaceContainer) {
        when {
            plan.rail -> LazyColumn(Modifier.fillMaxSize(), state = state) {
                itemsIndexed(TABS) { _, item ->
                    NavigationTarget(item, selected, badge, select, Modifier.fillMaxWidth())
                }
            }
            plan.scrollBar -> LazyRow(Modifier.fillMaxWidth(), state = state) {
                itemsIndexed(TABS) { i, item ->
                    NavigationTarget(item, selected, badge, select, Modifier.width(plan.barSlots[i].dp))
                }
            }
            else -> Row(Modifier.fillMaxWidth()) {
                TABS.forEachIndexed { i, item ->
                    NavigationTarget(item, selected, badge, select, Modifier.weight(plan.barSlots[i]))
                }
            }
        }
    }
}

/** Material indicator and text use intrinsic height; never crop the label at large font scales. */
@Composable
private fun NavigationTarget(
    item: TabItem, selected: MainTab, badge: Int, select: (MainTab) -> Unit, modifier: Modifier,
) {
    val active = item.tab == selected
    val colors = MaterialTheme.colorScheme
    Column(
        modifier.selectable(active, role = Role.Tab, onClick = { select(item.tab) })
            .heightIn(min = 72.dp).padding(vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
    ) {
        val indicator = if (active) Modifier.background(colors.secondaryContainer, CircleShape) else Modifier
        Box(Modifier.size(64.dp, 32.dp).then(indicator), contentAlignment = Alignment.Center) {
            val ink = if (active) colors.onSecondaryContainer else colors.onSurfaceVariant
            if (item.tab == MainTab.Share && badge > 0) {
                BadgedBox(badge = {
                    Badge(Modifier.clearAndSetSemantics { contentDescription = requestBadgeLabel(badge) }) {
                        Text(badge.toString())
                    }
                }) { SeIcon(item.icon, contentDescription = null, tint = ink) }
            } else {
                SeIcon(item.icon, contentDescription = null, tint = ink)
            }
        }
        Text(item.label, style = MaterialTheme.typography.labelMedium, color = if (active) colors.onSurface else colors.onSurfaceVariant)
    }
}

@Composable
internal fun DeviceSettingsRoot(onBack: () -> Unit) {
    SettingsScreen(focus = null, onFocusHandled = {}, onBack = onBack)
}
