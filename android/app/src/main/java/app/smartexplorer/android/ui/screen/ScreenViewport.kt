package app.smartexplorer.android.ui.screen

import android.graphics.Bitmap
import android.view.PointerIcon
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.viewinterop.AndroidView
import kotlin.math.roundToInt

/** All five consumers use this same pixel-aligned rectangle, including the inverse mapping. */
internal data class ScreenViewport(
    val viewW: Float, val viewH: Float, val aspect: Float,
    val width: Float, val height: Float, val panX: Float, val panY: Float,
    val pixelsW: Int = 0, val pixelsH: Int = 0,
) {
    val left = ((viewW - width) / 2 + panX).roundToInt()
    val top = ((viewH - height) / 2 + panY).roundToInt()
    val content get() = Rect(left.toFloat(), top.toFloat(), left + width, top + height)
    val valid get() = width > 0 && height > 0

    /** Use the *drawn*, rounded origin, not the pre-rounding pan, as the previous focus. */
    fun resize(w: Float, h: Float, ratio: Float, imageW: Float, imageH: Float): ScreenViewport {
        fun project(oldView: Float, origin: Int, oldImage: Float, view: Float, image: Float): Float {
            val u = if (oldImage > 0f) (oldView / 2.0 - origin) / oldImage else 0.5
            val limit = ((image - view) / 2).coerceAtLeast(0f)
            return ((0.5 - u) * image).toFloat().coerceIn(-limit, limit)
        }
        return ScreenViewport(w, h, ratio, imageW, imageH,
            project(viewW, left, width, w, imageW), project(viewH, top, height, h, imageH))
    }

    /** Round the source pixel up into 0–65535: Windows and X11 round down on the way back. */
    fun toSource(x: Float, y: Float, sourceW: Int = pixelsW, sourceH: Int = pixelsH): Pair<Int, Int> {
        fun axis(value: Float, size: Float, pixels: Int): Int {
            if (size <= 0f) return 0
            if (pixels <= 0) return (value / size * 65_535f).toInt().coerceIn(0, 65_535)
            val pixel = (value / size * pixels).toInt().coerceIn(0, pixels - 1)
            val span = (pixels - 1).coerceAtLeast(1).toLong()
            return ((pixel * 65_535L + span - 1) / span).toInt()
        }
        return axis(x - left, width, sourceW) to axis(y - top, height, sourceH)
    }

    companion object {
        val Empty = ScreenViewport(0f, 0f, 1f, 0f, 0f, 0f, 0f)
    }
}

/** Lifetime: one source and fit/1:1 mode. A layout change never owns or opens a session. */
internal class ScreenProjection(private val nativePixels: Boolean) {
    private var revision by mutableIntStateOf(0)
    val transform = ViewTransform { revision++ }
    var shown = ScreenViewport.Empty
        private set
    private var sourceW = 0
    private var sourceH = 0

    fun measure(w: Int, h: Int, aspect: Float, pixelsW: Int, pixelsH: Int): ScreenViewport {
        @Suppress("UNUSED_VARIABLE") val redraw = revision
        // Keep the existing reset on a new stream size, not on a transient zero or a view resize.
        if (pixelsW > 0 && pixelsH > 0 && (sourceW != pixelsW || sourceH != pixelsH)) {
            sourceW = pixelsW
            sourceH = pixelsH
            transform.setSourceSize(if (nativePixels) pixelsW else null, if (nativePixels) pixelsH else null)
        }
        val ratio = if (sourceW > 0 && (pixelsW <= 0 || pixelsH <= 0)) 0f else aspect
        return transform.viewport(w.toFloat(), h.toFloat(), ratio).copy(pixelsW = pixelsW, pixelsH = pixelsH)
    }

    /** Only a committed composition changes the mapper's inverse transformation. */
    fun present(viewport: ScreenViewport) { shown = viewport }

    fun zoom(scale: Float, x: Float, y: Float): Unit = with(shown) {
        if (valid) transform.zoomBy(scale, x, y, viewW, viewH, aspect)
    }

    fun pan(dx: Float, dy: Float): Unit = with(shown) {
        if (valid && (nativePixels || transform.zoom > 1f)) transform.panBy(dx, dy, viewW, viewH, aspect)
    }
}

/** The Surface stays mounted through resizes. The Bitmap worker and cursor use its exact bounds. */
@Composable
internal fun ScreenPictureLayer(
    projection: ScreenProjection,
    session: ScreenSession?,
    ui: ScreenSessionState,
    aspect: Float,
    family: Boolean,
    pointer: PointerIcon?,
    bitmap: Bitmap?,
    bitmapFrame: ScreenPresentedFrame?,
    surfaceFrame: ScreenPresentedFrame?,
    pictures: Int,
    showFresh: Boolean,
    changingSource: Boolean,
    onSurface: (Surface?) -> Unit,
    onReady: (Boolean) -> Unit,
    onVisibility: (ScreenVisibilityFacts) -> Unit,
    onToggleBar: () -> Unit,
    controlInput: Modifier?,
) {
    val toggle by rememberUpdatedState(onToggleBar)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val viewport = projection.measure(constraints.maxWidth, constraints.maxHeight, aspect,
            ui.stream?.width ?: 0, ui.stream?.height ?: 0)
        SideEffect { projection.present(viewport) }
        val density = LocalDensity.current
        val placed = Modifier
            .offset { IntOffset(viewport.left, viewport.top) }
            .wrapContentSize(Alignment.TopStart, unbounded = true)
            .size(with(density) { viewport.width.toDp() }, with(density) { viewport.height.toDp() })
        fun presented(frame: ScreenPresentedFrame, surface: Boolean = false) {
            if (session?.isDisplayable(frame) == true) {
                session.confirmPresented(frame)
                onReady(true)
            } else if (surface && session?.awaitsAck(frame) == true) {
                session.confirmPresented(frame)
            }
        }
        AndroidView(
            factory = { ctx -> surfaceView(ctx, onSurface) },
            update = { view ->
                if (viewport.pixelsW > 0 && viewport.pixelsH > 0) {
                    view.holder.setFixedSize(viewport.pixelsW, viewport.pixelsH)
                }
                view.setPointerIcon(pointer)
            },
            modifier = placed.alpha(if (bitmap == null) 1f else 0f).drawWithContent {
                drawContent()
                if (viewport.valid && bitmap == null && !changingSource && showFresh) {
                    surfaceFrame?.let { presented(it, surface = true) }
                }
            },
        )
        val familyImageMissing = family && bitmap == null && surfaceFrame?.let { session?.isDisplayable(it) } != true
        if (changingSource || !showFresh || familyImageMissing) Box(placed.background(Color.Black))
        if (bitmap != null && session != null) {
            ScreenBitmap(bitmap, pictures, viewport.width.toInt(), viewport.height.toInt(), Modifier,
                viewport.viewW.toInt(), viewport.viewH.toInt(), viewport.left, viewport.top,
                identity = bitmapFrame, scaler = session.scaleWorker, onPresented = { presented(it) },
            ) { ready -> if (!ready) onReady(false) }
        }
        if (!family) ScreenCursorOverlay(session?.id ?: 0L, viewport.left.toFloat(), viewport.top.toFloat(),
            viewport.width, viewport.height)
        // The projection carries the current measured dimensions and aspect; replacing it
        // (source or 1:1 switch) cancels the gesture, not each successive pinch update.
        val gestures = controlInput ?: Modifier
            .pointerInput(projection, viewport.viewW, viewport.viewH, viewport.aspect) {
                detectTapGestures(onTap = { toggle() }, onDoubleTap = { projection.transform.reset() })
            }
            .pointerInput(projection, viewport.viewW, viewport.viewH, viewport.aspect) {
                detectTransformGestures { centroid, pan, zoom, _ ->
                    projection.zoom(zoom, centroid.x, centroid.y)
                    projection.pan(pan.x, pan.y)
                }
            }
        Box(Modifier.fillMaxSize().screenVisibility(viewport.content, viewport.pixelsW, viewport.pixelsH, onVisibility)
            .then(gestures))
    }
}

/** The surface the decoder renders on; [onSurface] hears when it exists and when it is gone (`null`). */
private fun surfaceView(context: android.content.Context, onSurface: (Surface?) -> Unit) = SurfaceView(context).apply {
    holder.addCallback(object : SurfaceHolder.Callback {
        override fun surfaceCreated(holder: SurfaceHolder) = onSurface(holder.surface)

        override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

        override fun surfaceDestroyed(holder: SurfaceHolder) = onSurface(null)
    })
}
