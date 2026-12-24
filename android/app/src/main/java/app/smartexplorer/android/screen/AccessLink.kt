package app.smartexplorer.android.screen

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.graphics.Bitmap
import android.graphics.ColorSpace
import android.hardware.HardwareBuffer
import android.os.Binder
import android.os.IBinder
import android.os.Looper
import android.os.Parcel
import android.os.RemoteException
import android.os.SystemClock
import android.util.Log
import java.util.NoSuchElementException
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Coordinates the single completion of an asynchronous `:access` screenshot request so that normal
 * delivery, `transact` failure, `:access` binder death, and watchdog timeout release native arena
 * leases and unblock `ScreenStillSource` at most once.
 */
internal class StillFlight<T>(
    private val hardware: AutoCloseable,
    private val software: AutoCloseable,
    private val done: (T?) -> Unit,
) {
    private val answered = AtomicBoolean(false)
    @Volatile private var cleanup: (() -> Unit)? = null

    fun attachCleanup(action: () -> Unit) {
        cleanup = action
        if (answered.get()) runCleanup()
    }

    private fun runCleanup() {
        val action = cleanup
        cleanup = null
        try {
            action?.invoke()
        } catch (_: RuntimeException) {
            Unit
        }
    }

    fun abort(): Boolean {
        if (!answered.compareAndSet(false, true)) return false
        try {
            runCleanup()
        } finally {
            try {
                software.close()
            } finally {
                try {
                    hardware.close()
                } finally {
                    done(null)
                }
            }
        }
        return true
    }

    fun complete(produce: () -> Pair<T?, Boolean>): Boolean {
        if (!answered.compareAndSet(false, true)) return false
        runCleanup()
        var value: T? = null
        var softwareTransferred = false
        try {
            val outcome = produce()
            value = outcome.first
            softwareTransferred = outcome.second
        } catch (_: RuntimeException) {
            value = null
            softwareTransferred = false
        } finally {
            try {
                if (!softwareTransferred) software.close()
            } finally {
                try {
                    hardware.close()
                } finally {
                    done(value)
                }
            }
        }
        return true
    }
}

/**
 * The main process's access to [ScreenControlService], which runs in `:access` ([AccessLinkService]).
 * Holders ([acquire]/[release]: screen sessions, the launcher bridge, one window-list reading) keep
 * the binding; it is made on first use, only while the person switched the service on, and dropped
 * with the last holder, so `:access` never keeps the main process alive and the main process binds
 * nothing while nobody needs it. Calls block their (non-main) thread until `:access` answers;
 * results that Android delivers later (a gesture's end, a screenshot) come back through a callback.
 */
internal object AccessLink {
    private const val TAG = "SmartExplorerAccess"

    /**
     * How long a call waits for the binding to connect: Android's own limit for a service to start
     * (`ActiveServices.SERVICE_TIMEOUT`, 20 s); after it the system treats the start as failed.
     */
    private const val CONNECT_WAIT_MS = 20_000L

    /**
     * How long a viewer's input waits for the binding to connect (round 12, S9 / Codex 12/15): the binding to the running
     * `:access` connects within a main-thread turn, so a longer wait means `:access` is starting anew. The input is then
     * refused with „did not answer in time“ instead of being performed seconds later, and the refusal reaches the viewer
     * while it still waits for it (`se screen input` waits this long plus the strokes, `cli/screen/input.rs`
     * `ANDROID_ANSWER`).
     */
    const val INPUT_CONNECT_WAIT_MS = 1_000L
    /** Rebind stuck pending bindings only after this duration so slow `:access` cold starts are not livelocked. */
    private const val STUCK_BIND_MS = 5_000L
    /** Watchdog ceiling for an accepted `takeScreenshot` call in `:access`. */
    internal const val STILL_TIMEOUT_MS = 10_000L

    private val stillWatchdog = Executors.newSingleThreadScheduledExecutor { runnable ->
        Thread(runnable, "access-still-watchdog").apply { isDaemon = true }
    }

    private val lock = java.lang.Object()
    private var holders = 0
    private var bound = false
    private var bindStartedAt = 0L
    private var app: Context? = null
    private var remote: IBinder? = null

    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, service: IBinder?) {
            synchronized(lock) {
                remote = service
                bindStartedAt = 0L
                lock.notifyAll()
            }
        }

        override fun onServiceDisconnected(name: ComponentName?) {
            // `:access` ended; the binding stays and Android connects again when it restarts.
            synchronized(lock) {
                remote = null
                if (bound) bindStartedAt = SystemClock.uptimeMillis()
            }
        }

        override fun onBindingDied(name: ComponentName?) {
            synchronized(lock) { unbindLocked(); lock.notifyAll() }
        }

        override fun onNullBinding(name: ComponentName?) {
            synchronized(lock) { unbindLocked(); lock.notifyAll() }
        }
    }

    fun acquire(context: Context) {
        synchronized(lock) {
            app = context.applicationContext
            holders++
        }
    }

    fun release() {
        synchronized(lock) {
            holders = (holders - 1).coerceAtLeast(0)
            if (holders == 0) unbindLocked()
        }
    }

    /** Runs [block] with a binding held only for its duration (one reading). */
    fun <T> held(context: Context, block: () -> T): T {
        acquire(context)
        try {
            return block()
        } finally {
            release()
        }
    }

    /** Whether the service runs now (switched on and connected by the system). */
    fun running(connectWaitMs: Long = CONNECT_WAIT_MS): Boolean =
        call(AccessProtocol.PING, connectWaitMs = connectWaitMs) { _, reply -> reply.readInt() == 1 } ?: false

    /** A global action (`GLOBAL_ACTION_*`); `false` when the service does not run or Android refused it. */
    fun global(action: Int): Boolean = call(AccessProtocol.GLOBAL, { it.writeInt(action) }) { _, reply -> reply.readInt() == 1 } ?: false

    /** The apps with a window on screen (package, label), the focused one first; empty without the service. */
    fun windowApps(): List<Pair<String, String>> = call(AccessProtocol.WINDOWS) { _, reply ->
        val count = reply.readInt().coerceIn(0, AccessProtocol.MAX_WINDOWS)
        List(count) { (reply.readString() ?: "") to (reply.readString() ?: "") }.filter { it.first.isNotEmpty() }
    } ?: emptyList()

    /**
     * Runs [action] in the service; [done] gets whether Android carried it out (`false` without the service).
     * [refusal] hears the kind of a refusal that has its own reason (`secret`: a field whose content is hidden, `field`:
     * the field refused the text, `timeout`: the switched-on service did not answer within [INPUT_CONNECT_WAIT_MS]).
     */
    fun perform(action: PhoneAction, refusal: (String) -> Unit = {}, done: (Boolean) -> Unit) {
        // The service is switched on but did not answer in time (round 12, S9): said as such, not as „no field“.
        fun unreachable() {
            val context = synchronized(lock) { app }
            if (context != null && ScreenControlService.enabled(context)) refusal("timeout")
        }
        when (action) {
            is PhoneAction.Stroke -> {
                val points = action.points.take(AccessProtocol.MAX_POINTS)
                val callback = callback { data ->
                    val code = data.readInt()
                    if (code == AccessProtocol.RESULT_SERVICE_OFF) unreachable()
                    done(code == AccessProtocol.RESULT_OK)
                }
                val sent = call(AccessProtocol.GESTURE, { data ->
                    data.writeStrongBinder(callback)
                    data.writeLong(action.durationMs)
                    data.writeInt(points.size)
                    points.forEach { (x, y) -> data.writeFloat(x); data.writeFloat(y) }
                }, INPUT_CONNECT_WAIT_MS) { _, _ -> true }
                if (sent != true) { unreachable(); done(false) }
            }
            is PhoneAction.Gesture -> {
                // Points shared among the strokes: the parcel stays within one stroke's bound.
                val strokes = action.strokes.take(GestureMapper.MAX_STROKES)
                val each = (AccessProtocol.MAX_POINTS / strokes.size.coerceAtLeast(1)).coerceAtLeast(1)
                val callback = callback { data ->
                    val code = data.readInt()
                    if (code == AccessProtocol.RESULT_SERVICE_OFF) unreachable()
                    done(code == AccessProtocol.RESULT_OK)
                }
                val sent = call(AccessProtocol.MULTI_GESTURE, { data ->
                    data.writeStrongBinder(callback)
                    data.writeInt(strokes.size)
                    strokes.forEach { stroke ->
                        val points = stroke.points.take(each)
                        data.writeLong(stroke.startMs)
                        data.writeLong(stroke.durationMs)
                        data.writeInt(points.size)
                        points.forEach { (x, y) -> data.writeFloat(x); data.writeFloat(y) }
                    }
                }, INPUT_CONNECT_WAIT_MS) { _, _ -> true }
                if (sent != true) { unreachable(); done(false) }
            }
            is PhoneAction.Text -> {
                val result = call(AccessProtocol.TEXT, { it.writeString(action.text) }, INPUT_CONNECT_WAIT_MS) { _, reply -> reply.readInt() }
                if (result == null || result == ScreenControlService.TEXT_SERVICE_OFF) unreachable()
                if (result == ScreenControlService.TEXT_HIDDEN) refusal("secret")
                if (result == ScreenControlService.TEXT_REFUSED) refusal("field")
                done(result == ScreenControlService.TEXT_DONE)
            }
            is PhoneAction.Global -> {
                val result = call(AccessProtocol.GLOBAL, { it.writeInt(action.action) }, INPUT_CONNECT_WAIT_MS) { _, reply -> reply.readInt() }
                if (result == null || result == -1) unreachable()
                done(result == 1)
            }
            is PhoneAction.Refused -> done(false)
        }
    }

    /**
     * One still of the whole display as ARGB_8888 within [budget], or `null` when Android refused
     * it (more than one per 333 ms, no display, service off). Both budget claims precede the
     * screenshot; a result larger than [expectedWidth] × [expectedHeight] is closed unread.
     */
    fun still(budget: ScreenCaptureBudget, expectedWidth: Int, expectedHeight: Int, done: (ScreenCaptureBitmap?) -> Unit) {
        val expected = ScreenFrameLimits.checkedBytes(expectedWidth, expectedHeight).toLong()
        val hardware = budget.claim(ScreenCaptureBudget.NATIVE_SURFACE, expected)
        val software = try {
            budget.claim(ScreenCaptureBudget.READBACK, expected)
        } catch (error: Throwable) {
            hardware.close(); throw error
        }
        val flight = StillFlight(hardware, software, done)
        val target = binder() ?: run {
            flight.abort()
            return
        }
        val deathRecipient = IBinder.DeathRecipient {
            Log.w(TAG, "Bedienungshilfe während Standbild beendet")
            flight.abort()
        }
        try {
            target.linkToDeath(deathRecipient, 0)
        } catch (_: RemoteException) {
            flight.abort()
            return
        }
        var timeoutFuture: ScheduledFuture<*>? = null
        flight.attachCleanup {
            timeoutFuture?.cancel(false)
            try {
                target.unlinkToDeath(deathRecipient, 0)
            } catch (_: NoSuchElementException) {
                Unit
            }
        }
        timeoutFuture = try {
            stillWatchdog.schedule({ flight.abort() }, STILL_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        } catch (error: RuntimeException) {
            flight.abort()
            return
        }
        val callback = callback { data ->
            flight.complete {
                var buffer: HardwareBuffer? = null
                try {
                    if (data.readInt() != 1) {
                        null to false
                    } else {
                        val colorSpace = colorSpaceOf(data.readInt())
                        val created = HardwareBuffer.CREATOR.createFromParcel(data)
                        buffer = created
                        var bitmapOut: ScreenCaptureBitmap? = null
                        val transferred = picture(created, colorSpace, expected, software) { bitmapOut = it }
                        bitmapOut to transferred
                    }
                } finally {
                    buffer?.close()
                }
            }
        }
        val data = Parcel.obtain()
        val reply = Parcel.obtain()
        val sent = try {
            data.writeStrongBinder(callback)
            target.transact(AccessProtocol.STILL, data, reply, 0)
        } catch (e: RemoteException) {
            Log.w(TAG, "Standbild-Anfrage nicht zugestellt: ${e.javaClass.simpleName}")
            false
        } catch (error: Throwable) {
            flight.abort()
            throw error
        } finally {
            data.recycle()
            reply.recycle()
        }
        if (!sent) {
            flight.abort()
        }
    }

    /** Copies [buffer] into a software picture charged to [software]; `true` when [deliver] got it. */
    private fun picture(
        buffer: HardwareBuffer,
        colorSpace: ColorSpace,
        expected: Long,
        software: ScreenCaptureLease,
        deliver: (ScreenCaptureBitmap?) -> Unit,
    ): Boolean {
        var wrapper: Bitmap? = null
        var bitmap: Bitmap? = null
        try {
            // A rotated result may use the same pixel count. A
            // larger result is closed before any product copy.
            val actual = ScreenFrameLimits.checkedBytes(buffer.width, buffer.height).toLong()
            if (actual > expected) { deliver(null); return false }
            wrapper = Bitmap.wrapHardwareBuffer(buffer, colorSpace)
            val source = wrapper ?: run { deliver(null); return false }
            if (source.byteCount.toLong() > expected) { deliver(null); return false }
            bitmap = source.copy(Bitmap.Config.ARGB_8888, false)
            val result = bitmap ?: run { deliver(null); return false }
            if (result.allocationByteCount.toLong() > expected) { deliver(null); return false }
            val owned = ScreenCaptureBitmap(result, software)
            bitmap = null
            deliver(owned)
            return true
        } finally {
            bitmap?.recycle()
            // wrapHardwareBuffer owns a distinct hardware reference.
            wrapper?.recycle()
        }
    }

    /** The named colour space of [id] (`ColorSpace.getId`); sRGB for an unnamed one. */
    private fun colorSpaceOf(id: Int): ColorSpace {
        val named = ColorSpace.Named.values()
        return if (id in named.indices) ColorSpace.get(named[id]) else ColorSpace.get(ColorSpace.Named.SRGB)
    }

    /** A binder that takes one asynchronous answer of `:access`. */
    private fun callback(onResult: (Parcel) -> Unit): IBinder = object : Binder() {
        override fun onTransact(code: Int, data: Parcel, reply: Parcel?, flags: Int): Boolean {
            if (code != AccessProtocol.RESULT) return super.onTransact(code, data, reply, flags)
            onResult(data)
            return true
        }
    }

    /**
     * One synchronous transaction; `null` when no binding is held, the service is off, it did not
     * connect in time, it is called on the main thread (which delivers the connection) or `:access` died.
     */
    private fun <T> call(code: Int, write: (Parcel) -> Unit = {}, connectWaitMs: Long = CONNECT_WAIT_MS, read: (Int, Parcel) -> T): T? {
        val binder = binder(connectWaitMs) ?: return null
        val data = Parcel.obtain()
        val reply = Parcel.obtain()
        return try {
            write(data)
            binder.transact(code, data, reply, 0)
            read(code, reply)
        } catch (e: RemoteException) {
            Log.w(TAG, "Bedienungshilfe nicht erreicht: ${e.javaClass.simpleName}")
            null
        } finally {
            data.recycle()
            reply.recycle()
        }
    }

    private fun binder(connectWaitMs: Long = CONNECT_WAIT_MS): IBinder? {
        synchronized(lock) {
            val context = app ?: return null
            if (holders == 0 || !ScreenControlService.enabled(context)) {
                unbindLocked()
                return null
            }
            if (!bound) bindLocked(context)
            if (Looper.myLooper() == Looper.getMainLooper()) return remote
            val deadline = SystemClock.uptimeMillis() + connectWaitMs
            while (bound && remote == null) {
                val left = deadline - SystemClock.uptimeMillis()
                if (left <= 0) break
                try {
                    lock.wait(left)
                } catch (e: InterruptedException) {
                    Thread.currentThread().interrupt()
                    break
                }
            }
            if (bound && remote == null && bindStartedAt > 0L && SystemClock.uptimeMillis() - bindStartedAt >= STUCK_BIND_MS) {
                unbindLocked()
            }
            return remote
        }
    }

    private fun bindLocked(context: Context) {
        bindStartedAt = SystemClock.uptimeMillis()
        bound = try {
            context.bindService(Intent(context, AccessLinkService::class.java), connection, Context.BIND_AUTO_CREATE)
        } catch (e: SecurityException) {
            Log.w(TAG, "Bedienungshilfe nicht gebunden", e)
            false
        }
        if (!bound) unbindQuietly(context)
    }

    private fun unbindLocked() {
        val context = app
        if (bound && context != null) unbindQuietly(context)
        bound = false
        bindStartedAt = 0L
        remote = null
    }

    private fun unbindQuietly(context: Context) {
        try {
            context.unbindService(connection)
        } catch (e: IllegalArgumentException) {
            // Not registered: nothing to undo.
        }
    }
}
