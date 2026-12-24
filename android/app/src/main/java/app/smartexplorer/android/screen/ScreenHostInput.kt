package app.smartexplorer.android.screen

import android.util.Log
import app.smartexplorer.android.api.ScreenApi
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.NativeBridge
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlin.concurrent.thread
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.longOrNull

/**
 * Single ordered input reader for [ScreenHostControl]: pulls viewer input batches from the native
 * core (`screenControl(0, ...)`) and dispatches them through [AccessLink] to `:access`.
 */
internal class ScreenHostInput(
    private val hasSessions: () -> Boolean,
    private val hasSession: (Long) -> Boolean,
    private val displaySize: () -> Pair<Int, Int>,
    private val pollMs: Int,
) {
    private var reader: Thread? = null

    @Synchronized
    fun ensureRunning() {
        if (reader != null) return
        reader = thread(name = "screen-input", isDaemon = true) {
            try {
                val mappers = HashMap<Long, GestureMapper>()
                while (readerContinues()) {
                    val raw = try {
                        NativeBridge.screenControl(0, pollMs)
                    } catch (e: LinkageError) {
                        return@thread
                    } ?: continue
                    val message = try {
                        Core.json.parseToJsonElement(raw) as? JsonObject
                    } catch (e: IllegalArgumentException) {
                        null
                    } ?: continue
                    val events = message["events"] as? JsonArray ?: continue
                    val owner = (message["session"] as? JsonPrimitive)?.longOrNull ?: 0L
                    val perform = (message["perform"] as? JsonPrimitive)?.booleanOrNull ?: true
                    val mapper = mappers.getOrPut(owner) { GestureMapper({ displaySize().first }, { displaySize().second }) }
                    val actions = mapper.map(events)
                    mappers.keys.retainAll { it == 0L || hasSession(it) }
                    if (!perform) continue
                    var refused: String? = null
                    var gone = false
                    for (action in actions) {
                        if (!hasSessions() || (owner != 0L && !hasSession(owner))) {
                            gone = true
                            break
                        }
                        val done = CountDownLatch(1)
                        val performed = AtomicBoolean(false)
                        val reason = AtomicReference<String?>(null)
                        AccessLink.perform(action, { kind -> reason.set(kind) }) { ok ->
                            performed.set(ok)
                            done.countDown()
                        }
                        val wait = when (action) {
                            is PhoneAction.Stroke -> action.durationMs
                            is PhoneAction.Gesture -> action.strokes.maxOfOrNull { it.startMs + it.durationMs } ?: 0L
                            else -> 0L
                        }
                        val answered = done.await(wait + STROKE_GRACE_MS, TimeUnit.MILLISECONDS)
                        if (refused == null && (!answered || !performed.get())) {
                            refused = when {
                                !answered -> "timeout"
                                reason.get() != null -> reason.get()
                                action is PhoneAction.Refused -> action.kind
                                action is PhoneAction.Stroke || action is PhoneAction.Gesture -> "gesture"
                                action is PhoneAction.Text -> "text"
                                else -> "action"
                            }
                        }
                        if (refused == "timeout") break
                    }
                    val kind = refused
                    val batch = (message["batch"] as? JsonPrimitive)?.longOrNull ?: 0L
                    if (!gone && owner != 0L && (kind != null || batch > 0L)) {
                        try {
                            runBlocking { ScreenApi.inputSettled(owner, batch, kind) }
                        } catch (e: CoreException) {
                            Log.w(TAG, "Eingabeergebnis nicht gemeldet: ${e.message}")
                        }
                    }
                }
            } finally {
                synchronized(this) { if (reader === Thread.currentThread()) reader = null }
            }
        }
    }

    @Synchronized
    private fun readerContinues(): Boolean {
        if (hasSessions()) return true
        reader = null
        return false
    }

    private companion object {
        const val TAG = "SmartExplorerScreen"
        const val STROKE_GRACE_MS = 1_000L
    }
}
