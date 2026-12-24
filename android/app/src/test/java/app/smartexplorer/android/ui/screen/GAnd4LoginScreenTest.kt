package app.smartexplorer.android.ui.screen

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntSize
import app.smartexplorer.android.ui.common.frameBudget
import app.smartexplorer.android.ui.common.remainingBottom
import app.smartexplorer.android.ui.login.LoginViewport
import app.smartexplorer.android.ui.login.loginSasEnabled
import app.smartexplorer.android.ui.login.pauseLogin
import kotlin.math.abs
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GAnd4LoginScreenTest {
    @Test
    fun loginViewportReservesImageAndGuardsInput() {
        // A09: the keyboard already covers navigation. The long challenge scrolls beside the image.
        val height = 412 - 24 - remainingBottom(safeBottom = 24, imeBottom = 216, consumedBottom = 0)
        val wide = LoginViewport(915, height)
        assertEquals(280, wide.sideWidth)
        assertEquals(172, wide.safeHeight)
        assertEquals(76, frameBudget(height, footer = 96, target = 48).bodyHeight)
        assertEquals(280, LoginViewport(640, 479).sideWidth)
        assertEquals(0, LoginViewport(640, 480).sideWidth)
        val stacked = LoginViewport(639, 320)
        assertEquals(0, stacked.sideWidth)
        val rest = frameBudget(320, footer = 96, target = 48).bodyHeight
        assertEquals(89, stacked.detailLimit(rest))
        assertEquals(96, 144 - stacked.detailLimit(144))
        assertEquals(0, stacked.detailLimit(95))
        assertTrue(frameBudget(80, footer = 96, target = 48).scrollTogether)

        assertTrue(loginSasEnabled(true, true, true, true, false))
        for (missing in 0..4) {
            assertFalse(loginSasEnabled(missing != 0, missing != 1, missing != 2, missing != 3, missing == 4))
        }
        val calls = mutableListOf<String>()
        pauseLogin({ calls.add("disable") }, { calls.add("release") }, { calls.add("close") })
        assertEquals(listOf("disable", "release", "close"), calls)
    }

    @Test
    fun screenViewportKeepsZoomFocusAndPixelMapping() {
        // A10: at the left edge, even an intervening zero-size pass must not lose the old focus.
        val transform = ViewTransform()
        val aspect = 16f / 9f
        transform.zoomBy(3f, 600f, 400f, 1200f, 800f, aspect)
        transform.panBy(1200f, 0f, 1200f, 800f, aspect)
        assertEquals(1200f, transform.panX, 0f)
        assertFalse(transform.viewport(0f, 640f, aspect).valid)
        assertFalse(transform.viewport(360f, 0f, aspect).valid)
        val resized = transform.viewport(360f, 640f, aspect)
        assertEquals(3f, transform.zoom, 0f)
        assertEquals(1080f, resized.width, 0f)
        assertEquals(360f, resized.panX, 0f)
        assertEquals(0, resized.left)
        val window = Rect(0f, 0f, 360f, 640f)
        val facts = ScreenVisibilityFacts(true, window, window, resized.content, 1920, 1080)
        assertEquals("visible", facts.report(1).state)
        assertEquals("hidden", facts.copy(visible = false).report(2).state)
        for ((x, y) in listOf(0f to 16f, 179f to 320f, 359f to 623f)) {
            val (u, v) = resized.toSource(x, y, 1920, 1080)
            val pixelX = u * 1919 / 65_535
            val pixelY = v * 1079 / 65_535
            assertTrue(abs(resized.left + pixelX * resized.width / 1920 - x) <= 1f)
            assertTrue(abs(resized.top + pixelY * resized.height / 1080 - y) <= 1f)
        }
        val mapper = ScreenInputMapper(InputHost.ANDROID, InputConfig(500, 8f, 64f),
            toSource = { x, y -> resized.toSource(x, y, 1920, 1080) })
        mapper.onTouch(TouchKind.DOWN, 10, listOf(Finger(5, 179f, 320f)), 5)
        val start = mapper.drain().single()
        mapper.onTouch(TouchKind.CANCEL, 20, emptyList())
        val cancel = mapper.releaseAll().single()
        assertEquals("\"cancel\"", cancel["phase"].toString())
        assertEquals(start["x"], cancel["x"])
        assertEquals(start["y"], cancel["y"])
        assertTrue(mapper.releaseAll().isEmpty())

        transform.nativePixels(1920, 1080)
        transform.panBy(-200f, 120f, 1200f, 800f, aspect)
        val native = transform.viewport(360f, 640f, aspect)
        assertEquals(1920f, native.width, 0f)
        assertEquals(-200f, native.panX, 0.01f)
        assertEquals(120f, native.panY, 0.01f)
        transform.reset()
        assertEquals(0f, transform.viewport(360f, 640f, aspect).panX, 0f)
    }

    @Test
    fun screenFooterSeparatesSessionAndFullscreenActions() {
        // A14: measure both a single-row pair and a wrapped pair at the safe width.
        val actions = screenActions(ended = true, family = false, immersive = true, barVisible = true)
        assertEquals(listOf(ScreenAction.Reconnect, ScreenAction.Close, ScreenAction.ExitFullscreen), actions)
        for (width in listOf(296, 440)) {
            val sizes = listOf(IntSize(190, 64), IntSize(125, 48), IntSize(width, 80))
            val plan = footerLayout(width, actions, sizes)
            assertEquals(if (width == 296) 192 else 144, plan.size.height)
            sizes.forEachIndexed { index, size ->
                val at = plan.offsets[index]
                assertTrue(at.x >= 0 && at.y >= 0 && at.x + size.width <= width)
                assertTrue(at.y + size.height <= plan.size.height)
                for (prior in 0 until index) {
                    val before = plan.offsets[prior]
                    assertTrue(before.x + sizes[prior].width <= at.x || before.y + sizes[prior].height <= at.y)
                }
            }
        }
        assertEquals(listOf(ScreenAction.Close), screenActions(true, true, true, true))
        assertEquals(listOf(ScreenAction.ExitFullscreen), screenActions(false, false, true, true))
        assertEquals(actions.take(2), screenActions(true, false, true, false))
        assertTrue(screenActions(false, true, true, true).isEmpty())
        assertTrue(screenActions(false, false, false, true).isEmpty())
    }

    @Test
    fun screenTimingPreservesWireOrderUnitsAndLegacyInfo() {
        fun stats(text: String) = Json.parseToJsonElement(text) as JsonObject
        val fixture = stats("""{
            "frameTiming":1, "rttMs":0, "chain":{"delivery":"reliable"},
            "stations":{"networkRaw":{"p50Us":-7,"p95Us":0},"capture":{"p50Us":24}}
        }""")
        val timing = ChainTiming.of(fixture)
        assertEquals("Bildzeitmessung: frame_timing_v1 aktiv\nUmlaufzeit (RTT): 0 ms", timing.timingText())
        assertEquals(listOf("Netzwerk roh · p50: -7 µs · p95: 0 µs", "Aufnahme · p50: 24 µs · p95: nicht gemeldet"),
            timing.stations.map { it.stationText() })
        assertEquals("Übertragung TCP", ScreenDelivery.infoParts(DeliveryReport.of(fixture), true).first())

        val invalid = ChainTiming.of(stats("""{"frameTiming":"1","rttMs":-1,"stations":{
            "encode":{"p50Us":-1,"p95Us":"0"},"send":false,"unknown":{"p50Us":1},
            "inputRaw":{"p50Us":-12,"p95Us":1.5},"tickJitter":{"p50Us":18446744073709551615}
        }}"""))
        assertNull(invalid.frameTiming)
        assertNull(invalid.rttMs)
        assertEquals(listOf("Kodierung", "Versand", "Eingabe roh", "Taktabweichung"), invalid.stations.map { it.label })
        assertTrue(invalid.stations.take(2).all { it.p50Us == null && it.p95Us == null })
        assertEquals("-12", invalid.stations[2].p50Us)
        assertNull(invalid.stations[2].p95Us)
        assertEquals("18446744073709551615", invalid.stations.last().p50Us)
        val legacy = stats("""{"path":"direct"}""")
        assertEquals(ChainTiming(null, null, emptyList()), ChainTiming.of(legacy))
        assertEquals(listOf("Übertragung nicht gemeldet (ältere Version)", "Bildweg QUIC-Strom (direkt)"),
            ScreenDelivery.infoParts(DeliveryReport.of(legacy), true))
    }
}
