package app.smartexplorer.android.ui.vaults

import app.smartexplorer.android.api.SyncJob

/** The wire kind and its argument always change together. Locators are opaque core values. */
internal sealed class VaultSyncTarget(val kind: String, val with: String?) {
    object Replica : VaultSyncTarget("replica", null)
    data class Site(val id: String) : VaultSyncTarget("site", id)
    data class Location(val locator: String) : VaultSyncTarget("location", locator)
}

internal enum class VaultSyncDirection(val value: String, val label: String) {
    Both(SyncJob.DIRECTION_BOTH, "Beide Richtungen"),
    ToCopy(SyncJob.DIRECTION_A_TO_B, "Nur zur Kopie"),
    FromCopy(SyncJob.DIRECTION_B_TO_A, "Nur von der Kopie"),
}

/** Identity, not just the site, distinguishes two consecutive visits to the picker. */
internal class LocationPending(val source: String) {
    val with: String? = null
}

internal data class VaultSyncDraft(
    val source: String,
    val name: String,
    val direction: VaultSyncDirection = VaultSyncDirection.Both,
    val confirmed: VaultSyncTarget = VaultSyncTarget.Replica,
    val pending: LocationPending? = null,
) {
    fun replica() = copy(confirmed = VaultSyncTarget.Replica, pending = null)
    fun site(id: String) = copy(confirmed = VaultSyncTarget.Site(id), pending = null)
    fun openPicker() = copy(pending = LocationPending(source))

    fun finishPicker(picker: LocationPending, locator: String?): VaultSyncDraft {
        if (pending !== picker || source != picker.source) return this
        return copy(
            confirmed = if (locator == null) confirmed else VaultSyncTarget.Location(locator),
            pending = null,
        )
    }

    /** Take the immutable snapshot at the click, not when the coroutine gets scheduled. */
    fun submission(): VaultSyncDraft? = takeIf { pending == null }
}
