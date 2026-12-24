package app.smartexplorer.android.ui.analytics

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.smartexplorer.android.api.AnalyzeChild
import app.smartexplorer.android.api.AnalyzeKind
import app.smartexplorer.android.ui.common.Format

/** Largest number of children drawn as own rectangles; the rest share one "Weitere" tile. */
private const val MAX_TILES = 60

/** Tile colors by type (spec F19 "Farbe nach Typ"); fixed mid tones, readable in both themes. */
internal enum class TileKind(val label: String, val color: Color) {
    Folder("Ordner", Color(0xFF6B93D6)),
    Image("Bilder", Color(0xFF66BB6A)),
    Video("Videos", Color(0xFFE57373)),
    Audio("Audio", Color(0xFFBA68C8)),
    Archive("Archive", Color(0xFFFFB74D)),
    Document("Dokumente", Color(0xFF4DB6AC)),
    Other("Sonstige", Color(0xFF90A4AE)),

    /** Installed apps as Android reports them ("≈ Apps (laut Android)" and its rows). */
    Apps("Apps", Color(0xFFDCE775)),

    /** Folders Android locks for every app (`Android/data|obb`). */
    Protected("Geschützt", Color(0xFFA1887F)),

    /** Display-only estimates from platform figures. */
    Estimated("Laut Android", Color(0xFFCFD8DC)),
}

private val EXTENSIONS: Map<String, TileKind> = buildMap {
    listOf("jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "svg", "dng", "raw").forEach { put(it, TileKind.Image) }
    listOf("mp4", "mkv", "mov", "avi", "webm", "3gp", "m4v", "wmv").forEach { put(it, TileKind.Video) }
    listOf("mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "wma").forEach { put(it, TileKind.Audio) }
    listOf("zip", "7z", "rar", "tar", "gz", "tgz", "xz", "bz2", "zst", "apk", "iso").forEach { put(it, TileKind.Archive) }
    listOf("pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "txt", "md", "epub").forEach {
        put(it, TileKind.Document)
    }
}

internal fun tileKind(child: AnalyzeChild): TileKind = when (child.rowKind) {
    AnalyzeKind.Protected -> TileKind.Protected
    AnalyzeKind.Rest -> TileKind.Estimated
    AnalyzeKind.Apps, AnalyzeKind.App -> TileKind.Apps
    AnalyzeKind.Dir -> TileKind.Folder
    AnalyzeKind.Aggregate -> if (child.isDir) TileKind.Folder else TileKind.Other
    AnalyzeKind.File -> EXTENSIONS[child.name.substringAfterLast('.', "").lowercase()] ?: TileKind.Other
}

/** Index in the original list, never a name lookup: equal names may identify different folders. */
internal class Tile(
    val row: Int?,
    val label: String,
    val size: Long,
    val color: Color,
    tappable: Boolean,
) {
    val openRow: Int? = row?.takeIf { tappable }
}

internal fun tileActionLabel(number: Int, name: String, bytes: Long, total: Long): String =
    "Kachel $number öffnen: $name · ${Format.size(bytes)} · ${(shareOf(bytes, total) * 100).toInt()} %"

internal fun tileNumbers(tiles: List<Tile>): Map<Int, Int> =
    tiles.mapIndexedNotNull { index, tile -> tile.row?.let { it to index + 1 } }.toMap()

/** Hit testing never enlarges the cell, even when it is narrower than a touch target. */
internal fun tileHit(tiles: List<Tile>, width: Float, height: Float, x: Float, y: Float): Int? =
    Treemap.squarify(tiles.map { it.size }, width, height)
        .firstOrNull { it.contains(x, y) }?.let { tiles[it.index].openRow }

/**
 * The same [tiles] supply exact tap bounds, focus outlines and the numbered list actions.
 * Only draw a measured, complete label. For small cells prefer the list number to a fragment.
 */
@Composable
private fun TreemapView(
    tiles: List<Tile>,
    focusedNumber: Int?,
    actions: List<CustomAccessibilityAction>,
    onOpen: (Int) -> Unit,
) {
    val currentOnOpen by rememberUpdatedState(onOpen)
    val measurer = rememberTextMeasurer(cacheSize = MAX_TILES * 2)
    val border = MaterialTheme.colorScheme.surface
    Canvas(
        Modifier
            .fillMaxWidth()
            .height(240.dp)
            .semantics {
                contentDescription = "Treemap der größten Einträge. Nummerierte Kacheln in der Liste unter der Grafik."
                customActions = actions
            }
            .pointerInput(tiles) {
                detectTapGestures(onTap = { offset ->
                    tileHit(tiles, size.width.toFloat(), size.height.toFloat(), offset.x, offset.y)?.let(currentOnOpen)
                })
            },
    ) {
        val cells = Treemap.squarify(tiles.map { it.size }, size.width, size.height)
        val padding = 4.dp.toPx()
        val style = TextStyle(color = Color(0xDE000000), fontSize = 11.sp)
        cells.forEach { cell ->
            val tile = tiles[cell.index]
            val topLeft = Offset(cell.left, cell.top)
            val cellSize = Size(cell.width, cell.height)
            drawRect(color = tile.color, topLeft = topLeft, size = cellSize)
            drawRect(color = border, topLeft = topLeft, size = cellSize, style = Stroke(width = 1.dp.toPx()))
            val number = cell.index + 1
            clipRect(cell.left, cell.top, cell.left + cell.width, cell.top + cell.height) {
                if (number == focusedNumber) {
                    drawRect(Color.White, topLeft, cellSize, style = Stroke(width = 8.dp.toPx()))
                    drawRect(Color.Black, topLeft, cellSize, style = Stroke(width = 4.dp.toPx()))
                }
                val w = cell.width - 2 * padding
                val h = cell.height - 2 * padding
                if (w <= 0f || h <= 0f) return@clipRect
                val prefix = if (tile.row == null) "" else "$number · "
                val full = "$prefix${tile.label}\n${Format.size(tile.size)}"
                val layout = measurer.measure(full, style, softWrap = false, maxLines = 2)
                val label = when {
                    !layout.hasVisualOverflow && layout.size.width <= w && layout.size.height <= h -> layout
                    tile.row == null -> return@clipRect
                    else -> measurer.measure(number.toString(), style)
                }
                if (label.size.width <= w && label.size.height <= h) {
                    drawText(label, topLeft = Offset(cell.left + padding, cell.top + padding))
                }
            }
        }
    }
}

/** Color legend below the treemap (only kinds that occur). */
@Composable
internal fun TreemapLegend(children: List<AnalyzeChild>, modifier: Modifier = Modifier) {
    val kinds = remember(children) { children.map(::tileKind).distinct().sortedBy { it.ordinal } }
    Row(modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        kinds.forEach { kind ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Box(Modifier.size(10.dp).background(kind.color, RoundedCornerShape(2.dp)))
                Text(kind.label, style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}

internal fun tilesOf(children: List<AnalyzeChild>, measure: SizeMeasure): List<Tile> {
    val sorted = children.indices.filter { measure.of(children[it]) > 0 }.sortedByDescending { measure.of(children[it]) }
    val shown = sorted.take(MAX_TILES).map { row ->
        val child = children[row]
        Tile(row, child.name, measure.of(child), tileKind(child).color, child.tappable)
    }
    val rest = sorted.drop(MAX_TILES)
    if (rest.isEmpty()) return shown
    val label = "${rest.size} weitere"
    return shown + Tile(null, label, rest.sumOf { measure.of(children[it]) }, TileKind.Other.color.copy(alpha = 0.6f), false)
}

/** Bar for one list row: share of [size] in [total]. */
internal fun shareOf(size: Long, total: Long): Float = if (total <= 0) 0f else (size.toDouble() / total).coerceIn(0.0, 1.0).toFloat()

/** Treemap with its color legend; tile areas by [measure]. */
@Composable
internal fun TreemapBlock(
    children: List<AnalyzeChild>,
    tiles: List<Tile>,
    total: Long,
    focusedNumber: Int?,
    onOpen: (AnalyzeChild) -> Unit,
    modifier: Modifier = Modifier,
) {
    val actions = tiles.mapIndexedNotNull { index, tile ->
        val row = tile.openRow ?: return@mapIndexedNotNull null
        CustomAccessibilityAction(tileActionLabel(index + 1, tile.label, tile.size, total)) {
            onOpen(children[row])
            true
        }
    }
    // Android has only 32 custom-action IDs per node. Split the at most 60 targets
    // between the drawing and its legend; each also has a normal, focusable list action.
    val groupSize = MAX_TILES / 2
    val legend = if (actions.size <= groupSize) Modifier else Modifier.semantics {
        contentDescription = "Legende und weitere Kachelaktionen"
        customActions = actions.drop(groupSize)
    }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        TreemapView(tiles, focusedNumber, actions.take(groupSize)) { row -> onOpen(children[row]) }
        TreemapLegend(children, modifier = legend)
    }
}
