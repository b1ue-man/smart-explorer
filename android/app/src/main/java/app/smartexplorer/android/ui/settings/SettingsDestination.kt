package app.smartexplorer.android.ui.settings

import app.smartexplorer.android.ui.NavRequest
import java.io.Serializable

/** Persist the delivery, not a second copy of the intent. Equal requests get distinct revisions. */
internal data class SettingsDelivery(val focus: SettingsFocus, val revision: Long) : Serializable {
    fun afterHandled(handled: SettingsDelivery): SettingsDelivery? = takeUnless { it == handled }
}

internal fun settingsFocusFor(request: NavRequest): SettingsFocus? = when (request) {
    NavRequest.ShowUpdate -> SettingsFocus.Updates
    NavRequest.ShowBackgroundSettings -> SettingsFocus.Background
    NavRequest.ShowLauncherSettings -> SettingsFocus.Launcher
    else -> null
}

internal enum class SettingsDetail { Languages, ErrorLog, About }

/** Changing the area always discards its detail in the same assignment, including languages. */
internal data class SettingsDestination(
    val area: SettingsArea = SettingsArea.ThisDevice,
    val detail: SettingsDetail? = null,
) : Serializable {
    val languagesOpen: Boolean get() = detail == SettingsDetail.Languages

    fun back(): SettingsDestination = when {
        detail != null -> copy(detail = null)
        area == SettingsArea.Vaults -> SettingsDestination(SettingsArea.ThisDevice)
        else -> this
    }

    companion object {
        fun forFocus(focus: SettingsFocus): SettingsDestination = SettingsDestination(
            when (focus) {
                SettingsFocus.Updates -> SettingsArea.Updates
                SettingsFocus.Background -> SettingsArea.Background
                SettingsFocus.Launcher -> SettingsArea.Integration
            },
        )
    }
}

internal const val CONNECTIONS_SUMMARY = "SFTP, FTP/FTPS, SMB, WebDAV und Google Drive verwalten"
