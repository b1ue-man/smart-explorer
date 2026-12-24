package app.smartexplorer.android.launcher

import app.smartexplorer.android.launcher.model.Cell
import app.smartexplorer.android.launcher.model.GridGeometry
import app.smartexplorer.android.launcher.model.GridSpec
import app.smartexplorer.android.launcher.model.HomeItem
import app.smartexplorer.android.launcher.model.HomeLayout
import app.smartexplorer.android.launcher.model.Kinds
import app.smartexplorer.android.launcher.se.selectedSeEntries
import app.smartexplorer.android.launcher.ui.IndicatorColors
import app.smartexplorer.android.launcher.ui.LauncherPanelBounds
import app.smartexplorer.android.launcher.ui.MenuBounds
import app.smartexplorer.android.launcher.ui.MenuPress
import app.smartexplorer.android.launcher.ui.PageMarks
import app.smartexplorer.android.launcher.ui.menuTap
import app.smartexplorer.android.widget.WidgetCache
import app.smartexplorer.android.widget.WidgetRow
import app.smartexplorer.android.widget.WidgetSnapshot
import app.smartexplorer.android.widget.WidgetTarget
import app.smartexplorer.android.widget.rowDescription
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element

/** G-AND-6: production measurement policies and resources, without an Android runtime. */
class GAnd6LauncherWidgetTest {
    @Test
    fun panelsReserveControlsForHundredRowsAndIme() {
        val entries = (1..100).map { "id-$it" }
        val panel = LauncherPanelBounds.measure(320, false, title = 44, search = 0, footer = 64, row = 48)
        assertTrue(panel.pinTitle && panel.pinFooter)
        assertEquals(256, panel.listHeight + 44 + 64)
        val maxScroll = entries.size * 48 - panel.listHeight
        assertTrue(maxScroll > 0)
        assertTrue(entries.lastIndex * 48 - maxScroll >= 0)
        val wrapped = LauncherPanelBounds.measure(320, false, title = 64, search = 0, footer = 152, row = 48)
        assertTrue(wrapped.pinFooter)
        assertEquals(104, wrapped.listHeight)
        val keyboard = LauncherPanelBounds.measure(240, true, title = 44, search = 72, footer = 64, row = 48)
        assertTrue(keyboard.pinFooter && keyboard.pinSearch)
        assertEquals(60, keyboard.listHeight - 72)
        val small = LauncherPanelBounds.measure(170, true, title = 44, search = 72, footer = 64, row = 48)
        assertTrue(small.pinFooter)
        assertFalse(small.pinSearch || small.pinTitle)
        val tiny = LauncherPanelBounds.measure(90, true, title = 44, search = 72, footer = 64, row = 48)
        assertFalse(tiny.pinTitle || tiny.pinFooter || tiny.pinSearch)
        assertEquals(90, tiny.listHeight)

        // Already seeded or disappeared between selection and apply: neither enables Add.
        fun selected(vararg keys: String) = selectedSeEntries(entries, keys.toList()) { it.takeUnless { key -> key == "id-1" } }
        assertTrue(selected().isEmpty())
        assertTrue(selected("id-1", "removed").isEmpty())
        assertEquals(listOf("id-2", "id-100"), selected("id-100", "id-1", "id-2"))
    }

    @Test
    fun menuClampsCornersAndSeparatesScrollDragAndTap() {
        fun bounds(x: Int, y: Int, width: Int = 320) =
            MenuBounds.measure(width, 320, x, y, margin = 8, desiredWidth = 240, gap = 40, row = 48)
        val full = 7 * 48 + 16
        for (x in listOf(0, 320)) for (y in listOf(0, 320)) {
            val menu = bounds(x, y)
            assertEquals(240, menu.width)
            assertEquals(if (x == 0) 8 else 72, menu.x)
            assertEquals(272, menu.maxHeight)
            assertEquals(if (y == 0) 40 else 8, menu.y(menu.maxHeight))
            val scroll = full - menu.maxHeight
            assertTrue(scroll > 0)
            assertTrue(8 + 6 * 48 - scroll >= 0)
            assertTrue(8 + 7 * 48 - scroll <= menu.maxHeight)
        }
        assertEquals(184, bounds(200, 320, width = 200).width)
        assertEquals(1, bounds(5, 0, width = 12).width)
        val middle = bounds(160, 180)
        assertEquals(220, middle.y(64)) // fits below, even though there is more space above
        assertEquals(8, middle.y(middle.maxHeight))
        assertEquals(132, middle.maxHeight)
        val pending = MenuPress.Pending.moved(8f, 8f)
        assertFalse(pending.suppressTap)
        val scroll = pending.moved(9f, 8f).held()
        assertEquals(MenuPress.Scrolling, scroll)
        assertTrue(scroll.suppressTap)
        val drag = pending.held().moved(40f, 8f)
        assertEquals(MenuPress.Dragging, drag)
        assertTrue(drag.suppressTap)
        val calls = mutableListOf<String>()
        val close = { calls.add("close"); Unit }
        menuTap(close)
        assertEquals(listOf("close"), calls)
        menuTap(close) { calls.add("row") }
        assertEquals(listOf("close", "row", "close"), calls)
    }

    @Test
    fun measuredBandReservesDockAndOnlyProjectsStoredCells() {
        assertEquals(48f, GridGeometry.INDICATOR_DP, 0f)
        val normal = GridGeometry.bands(640, 56, labelHeightPx = 20, density = 1f)
        assertEquals(48, normal.indicator)
        assertEquals(640 - 100 - 32 - 16, normal.areaH)
        assertEquals(normal.areaH + normal.indicator, normal.dockTop)
        assertEquals(640, normal.dockTop + normal.dockHeight)
        val large = GridGeometry.bands(800, 56, labelHeightPx = 65, density = 1.25f)
        assertEquals(75, large.indicator)
        assertEquals(800, large.dockTop + large.dockHeight)
        assertEquals(96, GridGeometry.bands(236, 56, 20, 1f).dockHeight)
        assertEquals(92, GridGeometry.bands(225, 56, 20, 1f).dockHeight)
        val stored = HomeLayout(
            grid = GridSpec(4, 5, 56),
            pages = listOf(listOf(item("last", Cell(3, 4)), item("first", Cell(0, 0)))),
            dock = listOf(item("dock", Cell(3, 0))),
            extra = JsonObject(emptyMap()),
        )
        val compact = GridGeometry.bands(320, 56, 52, 1f)
        val grid = GridGeometry.geometry(144f, compact.areaH.toFloat(), 56)
        val shown = GridGeometry.placeLayout(stored, grid.columns, grid.rows)
        assertEquals(listOf("dock", "first", "last"), (shown.pages.flatten() + shown.dock).map { it.id }.sorted())
        assertTrue(shown.pages.flatten().all { it.cell.x in 0 until grid.columns && it.cell.y in 0 until grid.rows })
        assertEquals(listOf("last" to Cell(3, 4), "first" to Cell(0, 0)), stored.pages.single().map { it.id to it.cell })
        assertEquals(Cell(3, 0), stored.dock.single().cell)
        assertEquals(Cell(3, 4), GridGeometry.placeLayout(stored, 4, 5).pages.single().single { it.id == "last" }.cell)
    }

    @Test
    fun opaquePageMarksKeepContrastAndTotalAcrossWindows() {
        val white = 0xFFFFFFFF.toInt()
        val black = 0xFF000000.toInt()
        val light = IndicatorColors.resolve(white, white, dark = false)
        val dark = IndicatorColors.resolve(black, black, dark = true)
        assertEquals(IndicatorColors(0xFFD5E3FF.toInt(), 0xFF001B3C.toInt()), light)
        assertEquals(IndicatorColors(0xFF004788.toInt(), 0xFFD5E3FF.toInt()), dark)
        // The specified dark pair exceeds 7.20:1. Compare both ratios before rounding.
        assertEquals(13.306519811873816, light.contrast, 1e-10)
        assertEquals(7.205241355225562, dark.contrast, 1e-10)
        assertEquals(light, IndicatorColors.resolve(0x7FFFFFFF, black, dark = false))
        assertEquals(dark, IndicatorColors.resolve(black, 0x7FFFFFFF, dark = true))
        assertEquals(IndicatorColors(white, black), IndicatorColors.resolve(white, black, dark = false))
        assertEquals(0..2, PageMarks.fit(0, 10, 36f).dots)
        assertEquals(3..5, PageMarks.fit(4, 10, 36f).dots)
        assertEquals(7..9, PageMarks.fit(9, 10, 36f).dots)
        val narrow = PageMarks.fit(4, 10, 35f)
        assertEquals("5/10", narrow.fraction)
        assertEquals("Seite 5 von 10", narrow.announcement)
        val single = PageMarks.fit(0, 1, 200f)
        assertTrue(single.dots.isEmpty())
        assertNull(single.fraction)
        assertEquals("Seite 1 von 1", single.announcement)
    }

    @Test
    fun minimumWidgetWidthKeepsFullNamesStatusAndClickIdentity() {
        val host = resource("layout/devices_widget.xml")
        val root = resource("layout/devices_widget_row.xml")
        val dot = root.getElementsByTagName("ImageView").item(0) as Element
        val column = root.getElementsByTagName("LinearLayout").item(0) as Element
        assertEquals("@+id/row_root", root.android("id"))
        assertEquals("horizontal", root.android("orientation"))
        assertEquals("wrap_content", root.android("layout_height"))
        assertEquals(48, root.dp("minHeight"))
        assertEquals("yes", root.android("importantForAccessibility"))
        assertEquals("no", dot.android("importantForAccessibility"))
        assertEquals("noHideDescendants", column.android("importantForAccessibility"))
        assertEquals("vertical", column.android("orientation"))
        assertEquals("1", column.android("layout_weight"))
        assertEquals("0dp", column.android("layout_width"))
        assertEquals("wrap_content", column.android("layout_height"))
        for (dir in listOf("xml", "xml-v31")) {
            val info = resource("$dir/devices_widget_info.xml")
            assertEquals(110, info.dp("minResizeWidth"))
            assertEquals(110, info.dp("minResizeHeight"))
            assertEquals("0", info.android("updatePeriodMillis"))
            assertEquals(76, info.dp("minResizeWidth") - 2 * host.dp("padding") - dot.dp("layout_width") - dot.dp("layout_marginEnd"))
        }
        val texts = column.getElementsByTagName("TextView")
        assertEquals(2, texts.length)
        for ((index, id) in listOf("row_name", "row_state").withIndex()) {
            val text = texts.item(index) as Element
            assertEquals("@+id/$id", text.android("id"))
            assertEquals(if (index == 0) "14sp" else "12sp", text.android("textSize"))
            assertEquals("match_parent", text.android("layout_width"))
            assertEquals("wrap_content", text.android("layout_height"))
            for (limit in listOf("ellipsize", "maxLines", "lines", "singleLine", "maxHeight")) assertEquals("", text.android(limit))
        }

        // Stress fixture: one-em advances at 200%, not a measurement of a host font.
        // Generate a shared prefix that fills several entire lines at the minimum width.
        val name = texts.item(0) as Element
        val advance = name.android("textSize").removeSuffix("sp").toInt() * 2
        val lineCapacity = 76 / advance
        val prefix = "Arbeitszimmer – " + "Ｍ".repeat(4 * lineCapacity)
        val rows = listOf(
            WidgetRow(prefix + "Nord", "Online", true, WidgetTarget.OpenLocation("share://north/")),
            WidgetRow(prefix + "Süd", "Zugriff ausstehend", false, WidgetTarget.SelectTab("Share")),
        )
        val snapshot = WidgetSnapshot(rows, "private-template-token")
        val restored = requireNotNull(WidgetCache.parse(WidgetCache.encode(snapshot)))
        assertEquals(snapshot, restored)
        val maxLines = name.android("maxLines").toIntOrNull() ?: Int.MAX_VALUE
        val visibleNames = restored.rows.map { it.name.chunked(lineCapacity).take(maxLines).joinToString("") }
        assertEquals(listOf(prefix + "Nord", prefix + "Süd"), visibleNames)
        assertEquals("openLocation" to "share://north/", restored.rows[0].target.wire())
        assertEquals("selectTab" to "Share", restored.rows[1].target.wire())
        assertEquals(
            listOf(prefix + "Nord, Online", prefix + "Süd, Zugriff ausstehend"),
            restored.rows.map { rowDescription(it.name, it.state) },
        )
    }

    private fun item(id: String, cell: Cell) =
        HomeItem(id = id, kind = Kinds.APP, cell = cell, attrs = JsonObject(emptyMap()))

    private fun Element.android(name: String): String = getAttribute("android:$name")

    private fun Element.dp(name: String): Int = android(name).removeSuffix("dp").toInt()

    private fun resource(path: String): Element {
        val file = generateSequence(File(System.getProperty("user.dir"))) { it.parentFile }
            .flatMap { base -> sequenceOf("src/main/res", "app/src/main/res", "android/app/src/main/res").map { File(base, "$it/$path") } }
            .first { it.isFile }
        val factory = DocumentBuilderFactory.newInstance()
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
        return factory.newDocumentBuilder().parse(file).documentElement
    }
}
