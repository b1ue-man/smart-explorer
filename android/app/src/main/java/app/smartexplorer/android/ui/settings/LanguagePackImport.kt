package app.smartexplorer.android.ui.settings

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import app.smartexplorer.android.api.TextApi
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.ui.common.Snackbars
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val MAX_PACK_BYTES = 16 * 1024 * 1024

/** The owner outlives the detail page and a configuration change; never retain an Activity. */
private class ImportOwner : ViewModel() {
    val imports = LanguagePackImport(viewModelScope)
}

internal class LanguagePackImport(private val scope: CoroutineScope) {
    data class Status(val busy: Boolean = false, val revision: Long = 0)
    private val current = MutableStateFlow(Status())
    val status = current.asStateFlow()

    fun start(operation: suspend () -> Boolean) {
        val before = current.value
        if (before.busy || !current.compareAndSet(before, before.copy(busy = true))) return
        scope.launch {
            var added = false
            try {
                added = operation()
            } finally {
                current.value = if (added) Status(revision = before.revision + 1) else before
            }
        }
    }
}

internal class LanguagePackPicker(val state: LanguagePackImport, val launch: () -> Unit)

@Composable
internal fun rememberLanguagePackImport(): LanguagePackPicker {
    val context = LocalContext.current.applicationContext
    val imports = viewModel { ImportOwner() }.imports
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) imports.start { addPack(context, uri) }
    }
    return LanguagePackPicker(imports) { picker.launch(arrayOf("*/*")) }
}

private suspend fun addPack(context: Context, uri: Uri): Boolean {
    try {
        val (name, encoded) = withContext(Dispatchers.IO) {
            val (filename, bytes) = readPick(context, uri)
            filename to Base64.encodeToString(bytes, Base64.NO_WRAP)
        }
        val added = TextApi.addPack(name, encoded)
        Snackbars.show("Sprachpaket „${added.name}“ hinzugefügt")
        return true
    } catch (e: CoreException) {
        Snackbars.show("Hinzufügen fehlgeschlagen: ${e.message ?: e.kind}")
    } catch (e: IOException) {
        Snackbars.show("Datei nicht lesbar: ${e.message ?: "unbekannter Fehler"}")
    } catch (e: SecurityException) {
        Snackbars.show("Kein Zugriff auf die Datei: ${e.message ?: "verweigert"}")
    }
    return false
}

/** Display name and bytes of the picked file; more than [MAX_PACK_BYTES] is refused. */
private fun readPick(context: Context, uri: Uri): Pair<String, ByteArray> {
    val resolver = context.contentResolver
    val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
        if (cursor.moveToFirst()) cursor.getString(0) else null
    } ?: uri.lastPathSegment?.substringAfterLast('/') ?: "sprache.sublime-syntax"
    val bytes = resolver.openInputStream(uri)?.use { input ->
        val out = java.io.ByteArrayOutputStream()
        val buffer = ByteArray(64 * 1024)
        while (true) {
            val read = input.read(buffer)
            if (read < 0) break
            out.write(buffer, 0, read)
            if (out.size() > MAX_PACK_BYTES) throw IOException("größer als 16 MiB")
        }
        out.toByteArray()
    } ?: throw IOException("Datei lässt sich nicht öffnen")
    return name to bytes
}
