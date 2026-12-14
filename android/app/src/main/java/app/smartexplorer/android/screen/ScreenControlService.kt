package app.smartexplorer.android.screen

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.Display
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import app.smartexplorer.android.launcher.gestures.GestureAvailability
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * The se accessibility service (plan 2026-10-17, SCR-M8, C1 Android L2, C3): the only way input of
 * another device reaches this phone, and the source of still pictures without the system dialog
 * (at most one per 333 ms). The user switches it on in the Android settings; nothing here turns it
 * on. Input comes only from the core's input channel, which carries the input of the one viewer
 * that holds control with the `ScreenControl` right while a full stream runs. It reads no event
 * content and logs nothing of the screen. Global actions also serve the launcher gestures (V6).
 *
 * It runs in its own process `:access` (manifest): Android keeps an enabled accessibility service
 * bound for good, and with it its process, so in the main process it kept the Rust core, the
 * daemon and Share alive without any foreground service. The main process reaches it only through
 * [AccessLinkService], bound while a screen session, the launcher bridge or the window list needs
 * it ([AccessLink]); the main process learns on/off from the system setting ([enabled]). Nothing
 * here touches the core.
 */
class ScreenControlService : AccessibilityService() {
    private val shots = Executors.newSingleThreadExecutor()
    private val shotLock=Any()
    private var shotRequests=0
    private var stoppingShots=false

    override fun onServiceConnected() {
        super.onServiceConnected()
        instance = this
    }

    override fun onUnbind(intent: Intent?): Boolean {
        instance = null
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        if (instance === this) instance = null
        synchronized(shotLock) {stoppingShots=true;if(shotRequests==0) shots.shutdown()}
        super.onDestroy()
    }

    // Events are not used: the service exists for gestures, actions, text and stills.
    override fun onAccessibilityEvent(event: AccessibilityEvent?) = Unit

    override fun onInterrupt() = Unit

    /** Dispatches [gesture]; [done] gets whether it completed. */
    fun gesture(gesture: GestureDescription, done: (Boolean) -> Unit) {
        val callback = object : GestureResultCallback() {
            override fun onCompleted(gestureDescription: GestureDescription?) = done(true)

            override fun onCancelled(gestureDescription: GestureDescription?) = done(false)
        }
        if (!dispatchGesture(gesture, callback, null)) done(false)
    }

    /**
     * Types [text] into the focused input field (`ACTION_SET_TEXT`) where its cursor is: a selection is replaced and
     * the cursor goes behind the typed text (Codex 9/13: the text was always appended at the end). A field without a
     * reported cursor gets it at the end as before. Answers one of the `TEXT_*` values.
     */
    fun appendText(text: String): Int {
        val cleaned = text.filterNot { it == '\u0008' || it == '\u007f' }
        if (cleaned.isEmpty()) return TEXT_DONE
        val node = focusedInput() ?: return TEXT_NO_FIELD
        // The node may come from the service's cache of window content; text and selection are read fresh, so a
        // quick second input builds on the first one (round 10, B7). A node that no longer exists is no field.
        if (!node.refresh()) return TEXT_NO_FIELD
        // A field whose content the service cannot see takes no text ([hidesContent]): with content it is refused with
        // its reason (round 10, 8); pasting is no way, it would overwrite the user's clipboard.
        if (hidesContent(node.isPassword, node.text, node.isShowingHintText, node.textSelectionStart, node.className)) {
            return TEXT_HIDDEN
        }
        val hidden = node.isPassword || node.text == null
        val current = if (node.isShowingHintText || hidden) "" else node.text?.toString().orEmpty()
        val (from, to) = node.textSelectionStart to node.textSelectionEnd
        val valid = from in 0..current.length && to in 0..current.length
        val start = if (valid) minOf(from, to) else current.length
        val end = if (valid) maxOf(from, to) else current.length
        val arguments = Bundle().apply {
            putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE,
                current.substring(0, start) + cleaned + current.substring(end))
        }
        // The field refused the text (read-only, or a view that takes no `ACTION_SET_TEXT`): its own reason (round 11,
        // M3). A node that vanished meanwhile is no field, so the viewer hears „no focused field“ (round 12, S8).
        if (!node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments)) {
            return if (node.refresh()) TEXT_REFUSED else TEXT_NO_FIELD
        }
        val cursor = start + cleaned.length
        node.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply {
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, cursor)
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, cursor)
        })
        return TEXT_DONE
    }

    /**
     * Deletes the selection or one code point before (`forward = false`, Backspace) or after
     * (`forward = true`, Delete) the cursor in the focused editable field while preserving
     * [hidesContent] protection on passwords/opaque fields.
     */
    fun deleteText(forward: Boolean): Int {
        val node = focusedInput() ?: return TEXT_NO_FIELD
        if (!node.refresh()) return TEXT_NO_FIELD
        if (hidesContent(node.isPassword, node.text, node.isShowingHintText, node.textSelectionStart, node.className)) {
            return TEXT_HIDDEN
        }
        val hidden = node.isPassword || node.text == null
        val current = if (node.isShowingHintText || hidden) "" else node.text?.toString().orEmpty()
        val (from, to) = node.textSelectionStart to node.textSelectionEnd
        val valid = from in 0..current.length && to in 0..current.length
        val start = if (valid) minOf(from, to) else current.length
        val end = if (valid) maxOf(from, to) else current.length
        val edit = deleteTextEdit(current, start, end, forward) ?: return TEXT_DONE
        val (updated, cursor) = edit
        val arguments = Bundle().apply {
            putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, updated)
        }
        if (!node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments)) {
            return if (node.refresh()) TEXT_REFUSED else TEXT_NO_FIELD
        }
        node.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply {
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, cursor)
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, cursor)
        })
        return TEXT_DONE
    }

    /**
     * „Enter“ in the focused input field (`ACTION_IME_ENTER`, API 30), falling back to inserting
     * `"\n"` in multi-line or non-IME-enter editors.
     */
    fun submitEnter(): Int {
        val node = focusedInput() ?: return TEXT_NO_FIELD
        if (!node.refresh()) return TEXT_NO_FIELD
        val imeEnterId = AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id
        val supportsImeEnter = node.actionList.any { it.id == imeEnterId }
        if (node.performAction(imeEnterId)) return TEXT_DONE
        if (node.isMultiLine || !supportsImeEnter) return appendText("\n")
        return if (node.refresh()) TEXT_REFUSED else TEXT_NO_FIELD
    }

    /**
     * The editable input field that has input focus. Searches `rootInActiveWindow` first, then
     * visible application windows (focused first) sharing one bounded BFS budget, and never
     * returns a non-editable fallback node.
     */
    private fun focusedInput(): AccessibilityNodeInfo? {
        val roots = ArrayList<AccessibilityNodeInfo>()
        rootInActiveWindow?.let { roots.add(it) }
        val activeWindowId = roots.firstOrNull()?.windowId
        windows
            .filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION && it.id != activeWindowId }
            .sortedByDescending { it.isFocused }
            .mapNotNull { it.root }
            .forEach { roots.add(it) }
        for (root in roots) {
            val found = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
            if (found != null && found.isEditable) return found
        }
        var visited = 0
        for (root in roots) {
            if (visited >= MAX_FOCUS_SEARCH_NODES) break
            val pending = ArrayDeque<AccessibilityNodeInfo>()
            pending.add(root)
            while (pending.isNotEmpty() && visited < MAX_FOCUS_SEARCH_NODES) {
                val node = pending.removeAt(0)
                visited++
                if (node.isFocused && node.isEditable) return node
                for (index in 0 until node.childCount) node.getChild(index)?.let { pending.add(it) }
            }
        }
        return null
    }

    /**
     * One screenshot of the whole display (secure windows show black there, A12) for [AccessLinkService]:
     * [done] gets Android's result, whose buffer the caller closes, or `null` when Android refused it
     * (more than one per 333 ms, no display). The main process turns it into a picture (`AccessLink.still`).
     */
    internal fun screenshot(done: (ScreenshotResult?) -> Unit) {
        val finished=AtomicBoolean(false)
        synchronized(shotLock) {
            if(stoppingShots) {done(null);return}
            shotRequests=Math.addExact(shotRequests,1)
        }
        fun finish() {
            if(!finished.compareAndSet(false,true)) return
            synchronized(shotLock) {shotRequests--;if(stoppingShots && shotRequests==0) shots.shutdown()}
        }
        try {takeScreenshot(
            Display.DEFAULT_DISPLAY,
            shots,
            object : TakeScreenshotCallback {
                override fun onSuccess(screenshot: ScreenshotResult) {
                    try {done(screenshot)} finally {finish()}
                }

                override fun onFailure(errorCode: Int) {
                    try {done(null)} finally {finish()}
                }
            },
        )} catch(error: RuntimeException) {finish();done(null)}
    }

    /** The apps with a window on screen (package, label), the focused one first. */
    fun windowApps(): List<Pair<String, String>> = windows
        .filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION }
        .sortedByDescending { it.isFocused }
        .mapNotNull { window -> window.root?.packageName?.toString()?.let { it to (window.title?.toString() ?: it) } }
        .distinctBy { it.first }

    companion object {
        /** The answers of [appendText]/[deleteText]/[submitEnter]. */
        const val TEXT_SERVICE_OFF = -1
        const val TEXT_NO_FIELD = 0
        const val TEXT_DONE = 1
        const val TEXT_HIDDEN = 2
        const val TEXT_REFUSED = 3

        /** Nodes the search for the focused field looks at, at most (a window rarely has more). */
        private const val MAX_FOCUS_SEARCH_NODES = 2_000

        @Volatile
        private var instance: ScreenControlService? = null

        /** The running service, `null` while the user has not switched it on. */
        fun current(): ScreenControlService? = instance

        /**
         * Whether the user switched the service on in the Android settings. The system writes the
         * entry in full or in the short form `<package>/.<rest>` ([GestureAvailability.listed]); the
         * main process has no service object of its own to fall back on (it runs in `:access`).
         */
        internal fun enabledFromSettings(
            accessibilityEnabled: Int,
            enabledServices: String?,
            packageName: String,
        ): Boolean = accessibilityEnabled == 1 &&
            GestureAvailability.listed(enabledServices, packageName, ScreenControlService::class.java.name)

        fun enabled(context: Context): Boolean {
            val on = Settings.Secure.getInt(context.contentResolver, Settings.Secure.ACCESSIBILITY_ENABLED, 0)
            val list = Settings.Secure.getString(context.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES)
            return enabledFromSettings(on, list, context.packageName)
        }

        /**
         * `on`, `off` or `restricted`: a sideloaded app on Android 13+ can only be switched on after
         * „Eingeschränkte Einstellungen zulassen“ in its app info. Android names no such state, so
         * `restricted` means: off, and the app was not installed from a store. Read from the system
         * setting: the main process asks it, and the service itself runs in `:access`.
         */
        fun state(context: Context): String = when {
            enabled(context) -> "on"
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && sideloaded(context) -> "restricted"
            else -> "off"
        }

        private fun sideloaded(context: Context): Boolean = try {
            val source = context.packageManager.getInstallSourceInfo(context.packageName)
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                source.packageSource != android.content.pm.PackageInstaller.PACKAGE_SOURCE_STORE
        } catch (e: Exception) {
            true
        }
    }
}
