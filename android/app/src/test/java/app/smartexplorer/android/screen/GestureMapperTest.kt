package app.smartexplorer.android.screen

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Regression tests for [GestureMapper] tap duration, jitter collapse and edge scrolling (M-C5). */
class GestureMapperTest {
    private fun mapper(w: Int = 1080, h: Int = 2400) = GestureMapper({ w }, { h })

    private fun pointer(x: Int, y: Int) = buildJsonObject {
        put("type", "pointer_abs")
        put("x", x)
        put("y", y)
    }

    private fun button(name: String, down: Boolean) = buildJsonObject {
        put("type", "button")
        put("button", name)
        put("down", down)
    }

    private fun wheel(dx: Int, dy: Int) = buildJsonObject {
        put("type", "wheel")
        put("dx", dx)
        put("dy", dy)
    }

    @Test
    fun screen_task_android_gesture_mapper_taps_slop_and_edge_scroll() {
        val m = mapper()

        // Same-timestamp laptop touchpad tap uses MIN_STROKE_MS (>= 40 ms) and collapses <= 4 px jitter.
        val tapEvents: JsonArray = buildJsonArray {
            add(pointer(32_768, 32_768))
            add(button("left", true))
            add(pointer(32_800, 32_780)) // < 1 px jitter
            add(button("left", false))
        }
        val tapActions = m.map(tapEvents, now = 1_000L)
        assertEquals(1, tapActions.size)
        val tap = tapActions[0] as PhoneAction.Stroke
        assertEquals(GestureMapper.MIN_STROKE_MS, tap.durationMs)
        assertTrue(tap.durationMs >= 40L)
        assertEquals(1, tap.points.size)

        // Real drag (> 4 px) keeps its path with consecutive duplicates removed.
        val dragEvents: JsonArray = buildJsonArray {
            add(pointer(10_000, 10_000))
            add(button("left", true))
            add(pointer(10_000, 10_000))
            add(pointer(20_000, 10_000))
            add(button("left", false))
        }
        val drag = m.map(dragEvents, now = 2_000L).single() as PhoneAction.Stroke
        assertEquals(2, drag.points.size)

        // Edge wheel scroll at y = 0 (scrolling up, dy < 0) shifts inward instead of becoming a 0-length tap.
        val topEdgeScroll: JsonArray = buildJsonArray {
            add(pointer(32_768, 0))
            add(wheel(0, -120))
        }
        val scroll = m.map(topEdgeScroll, now = 3_000L).single() as PhoneAction.Stroke
        assertEquals(2, scroll.points.size)
        assertNotEquals(scroll.points[0].second, scroll.points[1].second)
        assertTrue(scroll.points[0].second > 0f)
        assertEquals(0f, scroll.points[1].second, 0.01f)

        // Bottom edge scroll (y = max, dy > 0) also shifts inward cleanly.
        val bottomEdgeScroll: JsonArray = buildJsonArray {
            add(pointer(32_768, 65_535))
            add(wheel(0, 120))
        }
        val bottom = m.map(bottomEdgeScroll, now = 4_000L).single() as PhoneAction.Stroke
        assertNotEquals(bottom.points[0].second, bottom.points[1].second)
        assertTrue(bottom.points[0].second < 2399f)
        assertEquals(2399f, bottom.points[1].second, 0.01f)

        // Right-click contract stays Refused("button").
        val rightClick = m.map(buildJsonArray { add(button("right", true)) }, now = 5_000L)
        assertEquals(listOf(PhoneAction.Refused("button")), rightClick)
    }
}
