package app.smartexplorer.android.screen

import android.app.KeyguardManager
import android.content.Context
import android.database.ContentObserver
import android.hardware.display.DisplayManager
import android.media.projection.MediaProjection
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.util.Log
import android.view.Display
import android.view.WindowManager
import app.smartexplorer.android.api.ScreenApi
import app.smartexplorer.android.api.ScreenHostSession
import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.core.NativeBridge
import app.smartexplorer.android.core.ScreenHostStart
import app.smartexplorer.android.core.ScreenSessionChanged
import app.smartexplorer.android.service.AccessApprovalNotifier
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * The app side of this phone as screen host (plan 2026-10-17, SCR-M8): reports host capabilities
 * (`screen.hostPrereqs`), manages session lifecycles (`screenHostStart`), and coordinates
 * [ScreenHostCapture] and [ScreenHostInput]. Logs name sessions and operations only, never screen content.
 */
internal object ScreenHostControl {
    private const val TAG = "SmartExplorerScreen"
    private const val CONTROL_POLL_MS = 1_000
    private const val CLAIM_GRACE_MS = 700L
    private const val ACCESS_LIVE_ATTEMPTS = 3
    private const val ACCESS_LIVE_RETRY_MS = 400L

    /** The session id of an in-process capture probe (device tests only). */
    const val PROBE_SESSION = -1L

    @Volatile
    var probe: ((MediaProjection) -> Unit)? = null

    @Volatile
    private var probeProjection: MediaProjection? = null

    private val started = AtomicBoolean(false)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val sessions = ConcurrentHashMap<Long, HostSession>()
    private val pendingConsent = ConcurrentHashMap<Long, ScreenHostStart>()
    private val claimed: MutableSet<Long> = ConcurrentHashMap.newKeySet()
    private lateinit var app: Context
    @Volatile
    private var displayContext: Context? = null
    @Volatile
    private var cachedDisplaySize: Pair<Int, Int>? = null
    private val inputLoop = ScreenHostInput(
        hasSessions = { sessions.isNotEmpty() },
        hasSession = { sessions.containsKey(it) },
        displaySize = ::displaySize,
        pollMs = CONTROL_POLL_MS,
    )

    fun start(context: Context) {
        if (!started.compareAndSet(false, true)) return
        app = context.applicationContext
        displayContext = createDisplayContext(app)
        cachedDisplaySize = refreshDisplaySize()
        scope.launch {
            Core.events.collect { event ->
                when (event) {
                    is ScreenHostStart -> onStart(event)
                    is ScreenSessionChanged -> if (event.state == "ended") sessions[event.session]?.let(::teardown)
                    else -> Unit
                }
            }
        }
        try {
            val observer = object : ContentObserver(null) {
                override fun onChange(selfChange: Boolean) {
                    scope.launch { reportPrereqs() }
                }
            }
            app.contentResolver.registerContentObserver(
                Settings.Secure.getUriFor(Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES),
                false,
                observer,
            )
            app.contentResolver.registerContentObserver(
                Settings.Secure.getUriFor(Settings.Secure.ACCESSIBILITY_ENABLED),
                false,
                observer,
            )
        } catch (e: RuntimeException) {
            Log.w(TAG, "Bedienungshilfe-Einstellung wird nicht beobachtet: ${e.javaClass.simpleName}")
        }
        try {
            val manager = app.getSystemService(DisplayManager::class.java)
            manager?.registerDisplayListener(
                object : DisplayManager.DisplayListener {
                    override fun onDisplayAdded(displayId: Int) = Unit
                    override fun onDisplayRemoved(displayId: Int) = Unit
                    override fun onDisplayChanged(displayId: Int) {
                        if (displayId != Display.DEFAULT_DISPLAY) return
                        val previous = cachedDisplaySize
                        val current = refreshDisplaySize()
                        if (current != previous) scope.launch { reportPrereqs() }
                    }
                },
                Handler(Looper.getMainLooper()),
            )
        } catch (e: RuntimeException) {
            Log.w(TAG, "Display-Wechsel wird nicht beobachtet: ${e.javaClass.simpleName}")
        }
        scope.launch { reportPrereqs() }
    }

    /** Off the main thread: verifies `:access` liveness and refreshes display dimensions and app list. */
    suspend fun reportPrereqs(): Unit = withContext(Dispatchers.Default) {
        try {
            val configured = ScreenControlService.state(app)
            val accessibility = if (configured == "on") {
                AccessLink.acquire(app)
                val alive = try {
                    var ok = false
                    for (attempt in 0 until ACCESS_LIVE_ATTEMPTS) {
                        if (AccessLink.running(AccessLink.INPUT_CONNECT_WAIT_MS)) {
                            ok = true
                            break
                        }
                        if (attempt + 1 < ACCESS_LIVE_ATTEMPTS) delay(ACCESS_LIVE_RETRY_MS)
                    }
                    ok
                } finally {
                    AccessLink.release()
                }
                if (alive) "on" else "off"
            } else {
                configured
            }
            ScreenApi.prereqs(
                accessibility = accessibility,
                usageAccess = RunningApps.usageAccess(app),
                appWindowCapture = Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM,
                display = refreshDisplaySize(),
                encoders = ScreenEncoder.offers(),
                apps = RunningApps.list(app),
            )
        } catch (e: CoreException) {
            Log.w(TAG, "screen.hostPrereqs: ${e.kind}")
        }
    }

    private fun createDisplayContext(context: Context): Context? = try {
        val display = context.getSystemService(DisplayManager::class.java)?.getDisplay(Display.DEFAULT_DISPLAY)
        if (display != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            context.createWindowContext(display, WindowManager.LayoutParams.TYPE_APPLICATION, null)
        } else {
            null
        }
    } catch (e: RuntimeException) {
        null
    }

    private fun refreshDisplaySize(): Pair<Int, Int> {
        val wm = (displayContext ?: app).getSystemService(WindowManager::class.java)
        val bounds = wm.maximumWindowMetrics.bounds
        val size = bounds.width() to bounds.height()
        cachedDisplaySize = size
        return size
    }

    private fun displaySize(): Pair<Int, Int> = cachedDisplaySize ?: refreshDisplaySize()

    fun requestedSource(session: Long): String? = sessions[session]?.start?.source

    /** The consent activity of a question takes [session]; `false` when someone already did. */
    fun claim(session: Long): Boolean = claimed.add(session)

    /** A waiting full session of [deviceId] that no one claimed yet. */
    fun claimPending(deviceId: String): ScreenHostStart? =
        pendingConsent.values.firstOrNull { it.viewerDeviceId == deviceId && !it.still && claimed.add(it.session) }

    private suspend fun onStart(start: ScreenHostStart) {
        val session = HostSession(start, ::displaySize)
        AccessLink.acquire(app)
        sessions[start.session] = session
        scope.launch { reportPrereqs() }
        thread(name = "screen-control-${start.session}", isDaemon = true) { controlLoop(session) }
        inputLoop.ensureRunning()
        try {
            when {
                start.source == "synthetic" ->
                    ScreenApi.ready(start.session, start.maxWidth, start.maxHeight, "synthetic", false, false)
                ScreenProjectionIdentity.requiresPackageProof(start.source) -> requestConsent(start)
                start.still -> {
                    if (!AccessLink.running()) {
                        ScreenApi.ended(start.session, "accessibility_off")
                    } else {
                        val (width, height) = displaySize()
                        ScreenApi.ready(start.session, width, height, "tiles", false, false)
                    }
                }
                else -> requestConsent(start)
            }
        } catch (e: CoreException) {
            Log.w(TAG, "Bildschirmsitzung ${start.session}: ${e.kind}")
        }
        refreshNotification()
    }

    /** Asks the host user for the system dialog unless a consent activity claims the session. */
    private suspend fun requestConsent(start: ScreenHostStart) {
        pendingConsent[start.session] = start
        delay(CLAIM_GRACE_MS)
        if (!claim(start.session)) return
        val activity = AccessApprovalNotifier.foregroundActivity()
        if (activity != null) {
            try {
                activity.startActivity(ScreenConsentActivity.sessionIntent(activity, start))
                return
            } catch (e: RuntimeException) {
                Log.w(TAG, "Zustimmung nicht geöffnet: ${e.message}")
            }
        }
        if (!ScreenHostNotifier.showConsent(app, start)) ScreenApi.ended(start.session, "approval_unavailable")
    }

    private fun controlLoop(session: HostSession) {
        val id = session.start.session
        while (!session.ended) {
            val raw = try {
                NativeBridge.screenControl(id, CONTROL_POLL_MS)
            } catch (e: LinkageError) {
                Log.e(TAG, "screenControl fehlt in der nativen Bibliothek", e)
                return
            } ?: continue
            val message = try {
                Core.json.parseToJsonElement(raw) as? JsonObject
            } catch (e: IllegalArgumentException) {
                null
            } ?: continue
            when (message.screenText("op")) {
                "configure" -> synchronized(session.lock) {
                    try {
                        session.pendingCapture = null
                        session.config = parseEncoderConfig(message)
                        ScreenHostCapture.applyConfig(app, scope, session, ::displaySize, ::teardown)
                    } catch (error: RuntimeException) {
                        ScreenHostCapture.encoderFailed(
                            session,
                            session.config?.epoch ?: 0,
                            error.message ?: "Capturekonfiguration abgelehnt",
                        )
                    }
                }
                "capture_active" -> try {
                    ScreenHostCapture.setCaptureActive(
                        session,
                        active = message["active"] == JsonPrimitive(true),
                        request = message.screenLong("request"),
                    )
                } catch (e: RuntimeException) {
                    ScreenHostCapture.encoderFailed(session, session.config?.epoch ?: 0, "Capturezustand: ${e.message}")
                }
                "capture" -> synchronized(session.lock) {
                    val frame = message.screenLong("frameId")
                    if (frame > 0 && session.captureActive && !session.ended) {
                        val token = session.encoderToken
                        if (session.config?.hybrid == true && (token == null || session.encoderReadyToken !== token || session.frames == null)) {
                            session.pendingCapture = frame
                        } else {
                            session.frames?.capture(frame)
                        }
                    }
                }
                "keyframe" -> synchronized(session.lock) { session.encoder?.requestKeyFrame() }
                "bitrate" -> synchronized(session.lock) {
                    session.encoder?.setBitrate(message.screenLong("bps").coerceAtMost(Int.MAX_VALUE.toLong()).toInt())
                }
                "still" -> {
                    val projected = synchronized(session.lock) {
                        val config = session.config
                        val identity = session.identity
                        if (config == null) {
                            null
                        } else {
                            session.frames?.also { frames ->
                                frames.captureStill(message.screenLong("frameId")) { pixels ->
                                    ScreenHostCapture.captureCurrent(session, identity, config.epoch) &&
                                        ScreenHostCapture.pushStill(session, config, pixels)
                                }
                            }
                        }
                    }
                    // An app chosen in MediaProjection must never fall back to a full-display screenshot.
                    if (projected == null && session.start.still && session.projection == null && !session.ended) {
                        if (AccessLink.running()) session.still.capture {}
                    }
                }
                "consent" -> scope.launch { requestConsent(session.start) }
                "stop" -> teardown(session)
            }
        }
    }

    /** [ScreenHostService] holds the system dialog's projection for [session]. */
    fun attachProjection(context: Context, session: Long, projection: MediaProjection, gone: () -> Unit) {
        val taker = probe
        if (session == PROBE_SESSION && taker != null) {
            probeProjection = projection
            projection.registerCallback(
                object : MediaProjection.Callback() {
                    override fun onStop() {
                        probeProjection = null
                        gone()
                    }
                },
                Handler(Looper.getMainLooper()),
            )
            taker(projection)
            return
        }
        val host = sessions[session]
        if (host == null || host.ended) {
            projection.stop()
            gone()
            return
        }
        if (ScreenProjectionIdentity.requiresPackageProof(host.start.source)) {
            projection.stop()
            scope.launch { projectionFailed(session, ScreenProjectionIdentity.UNVERIFIED_APP) }
            gone()
            return
        }
        val identity = ScreenProjectionIdentity(projection)
        val attached = synchronized(host.lock) {
            if (host.ended || host.projection != null) {
                false
            } else {
                host.projection = projection
                host.identity = identity
                true
            }
        }
        if (!attached) {
            if (host.projection !== projection) projection.stop()
            gone()
            return
        }
        val callback = object : MediaProjection.Callback() {
            override fun onCapturedContentResize(width: Int, height: Int) {
                if (host.identity === identity && identity.resized(projection, width, height) && !host.ended) {
                    scope.launch {
                        ScreenHostCapture.reportProjectionReady(host, identity, projection, ::displaySize, ::teardown)
                    }
                }
            }

            override fun onStop() {
                if (host.identity === identity && identity.matches(projection) && !host.ended) {
                    identity.invalidate()
                    val locked = context.getSystemService(KeyguardManager::class.java)?.isKeyguardLocked == true
                    scope.launch { endQuietly(session, if (locked) "host_locked" else "host_stopped") }
                    teardown(host)
                }
                gone()
            }
        }
        try {
            projection.registerCallback(callback, Handler(Looper.getMainLooper()))
        } catch (_: RuntimeException) {
            scope.launch { projectionFailed(session, "capture_failed") }
            teardown(host)
            gone()
            return
        }
        pendingConsent.remove(session)
        scope.launch {
            ScreenHostCapture.reportProjectionReady(host, identity, projection, ::displaySize, ::teardown)
        }
        synchronized(host.lock) {
            try {
                ScreenHostCapture.applyConfig(app, scope, host, ::displaySize, ::teardown)
            } catch (error: RuntimeException) {
                ScreenHostCapture.encoderFailed(
                    host,
                    host.config?.epoch ?: 0,
                    error.message ?: "Capturekonfiguration abgelehnt",
                )
            }
        }
        refreshNotification()
    }

    suspend fun projectionFailed(session: Long, reason: String) {
        endQuietly(session, reason)
        sessions[session]?.let(::teardown)
    }

    fun projectionCount(): Int = sessions.values.count { it.projection != null } + (if (probeProjection != null) 1 else 0)

    fun releaseProjections() = sessions.values.filter { it.projection != null }.forEach(::teardown)

    /** „Beenden“ of the host user: every session ends. */
    suspend fun stopAll(context: Context) {
        try {
            ScreenApi.stop(null)
        } catch (e: CoreException) {
            Log.w(TAG, "screen.hostStop: ${e.kind}")
        }
        sessions.values.forEach(::teardown)
        ScreenHostNotifier.showSessions(context, emptyList())
    }

    fun sessionsView(): List<ScreenHostSession> = sessions.values.map {
        ScreenHostSession(
            session = it.start.session,
            source = if (it.identity != null) ScreenProjectionIdentity.SOURCE else it.start.source,
            still = it.start.still,
            viewerName = it.start.viewerName,
            viewerDeviceId = it.start.viewerDeviceId,
            projection = it.projection != null,
        )
    }

    private fun teardown(session: HostSession) {
        synchronized(session.lock) {
            if (session.ended) return
            session.ended = true
            session.still.close()
            session.identity?.invalidate()
            val source = session.synthetic
            val encoder = session.encoder
            session.display?.release()
            session.frames?.close()
            if (source != null) {
                session.synthetic = null
                session.encoder = null
                ScreenHostCapture.retireEncoder(session, source, encoder)
            } else {
                encoder?.release()
                session.encoder = null
            }
            session.projection?.stop()
            session.synthetic = null
            session.display = null
            session.encoder = null
            session.frames = null
            session.projection = null
            session.identity = null
        }
        val id = session.start.session
        sessions.remove(id)
        AccessLink.release()
        pendingConsent.remove(id)
        claimed.remove(id)
        ScreenHostNotifier.cancelConsent(app, id)
        refreshNotification()
    }

    private suspend fun endQuietly(session: Long, reason: String) {
        try {
            ScreenApi.ended(session, reason)
        } catch (_: CoreException) {
            // `not_found`: already ended.
        }
    }

    /** The ongoing notification of the sessions without MediaProjection (the service shows its own). */
    private fun refreshNotification() {
        ScreenHostNotifier.showSessions(app, sessionsView().filter { !it.projection && it.source != "synthetic" })
    }
}
