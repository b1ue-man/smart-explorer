package app.smartexplorer.android.ui.files

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheetProperties
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import app.smartexplorer.android.api.Roots

/** Only pass original locators, never display labels. Unknown provenance is fail-closed. */
fun isSensitiveLocation(location: String?): Boolean {
    if (location.isNullOrBlank()) return true
    val origin = location.removePrefix("zip://")
    return origin.startsWith("vault:", ignoreCase = true) || origin.isBlank()
}

internal fun fileWindowPolicy(sensitive: Boolean): SecureFlagPolicy =
    if (sensitive) SecureFlagPolicy.SecureOn else SecureFlagPolicy.Inherit

fun secureDialogProperties(
    sensitive: Boolean,
    usePlatformDefaultWidth: Boolean = true,
    dismissOnBackPress: Boolean = true,
    dismissOnClickOutside: Boolean = true,
): DialogProperties = DialogProperties(
    securePolicy = fileWindowPolicy(sensitive),
    usePlatformDefaultWidth = usePlatformDefaultWidth,
    dismissOnBackPress = dismissOnBackPress,
    dismissOnClickOutside = dismissOnClickOutside,
)

@OptIn(ExperimentalMaterial3Api::class)
fun secureSheetProperties(sensitive: Boolean): ModalBottomSheetProperties =
    ModalBottomSheetProperties(securePolicy = fileWindowPolicy(sensitive))

// BrowserTab keeps the old listing while loading a different target. Both can contribute text.
internal fun sensitiveTab(target: String, listing: String?, backend: String?): Boolean =
    isSensitiveLocation(target) || listing?.let(::isSensitiveLocation) == true ||
        backend.equals("vault", ignoreCase = true)

internal fun BrowserTab.hasSensitiveContent(): Boolean =
    sensitiveTab(location, listing?.location, listing?.backend) || scan?.root?.let(::isSensitiveLocation) == true

internal fun Roots.hasSensitivePlaces(): Boolean =
    storage.any { isSensitiveLocation(it.location) } || favorites.any { isSensitiveLocation(it.location) } ||
        recent.any { isSensitiveLocation(it.location) } || connections.any { isSensitiveLocation(it.location) } ||
        devices.any { isSensitiveLocation(it.location) } || rooms.any { isSensitiveLocation(it.location) } ||
        gdrive?.let { isSensitiveLocation(it.location) } == true

internal val TransferRequest.sensitive: Boolean
    get() = sources.isEmpty() || sources.any(::isSensitiveLocation) || isSensitiveLocation(targetDir) ||
        baseDir?.let(::isSensitiveLocation) == true
