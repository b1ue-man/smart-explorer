package app.smartexplorer.android.ui.share

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.smartexplorer.android.R
import app.smartexplorer.android.api.CodeRenewalInfo
import app.smartexplorer.android.api.DiscoveryOffer
import app.smartexplorer.android.api.RenewalWaiting
import app.smartexplorer.android.api.RightsPresetInfo
import app.smartexplorer.android.api.SHARE_DIRECT
import app.smartexplorer.android.api.ShareStatus
import app.smartexplorer.android.api.ShareServerInfo
import app.smartexplorer.android.ui.common.SeIcon
import app.smartexplorer.android.ui.more.ToggleSetting

/** Callbacks of the "Dieses Gerät" card. */
internal fun shareServerLabel(server: String?): String =
    if (server.isNullOrBlank()) "Kein Share-Server – nur LAN (Einstellungen → Dieses Gerät → Share-Server)"
    else "Share-Server: $server"

internal object DirectCodeText {
    const val COPY = "Direkt-Code kopieren"
    const val ADD = "Direkt-Code hinzufügen"
    const val TARGET = "Direkt-Code des Zielgeräts"
    const val RENEW = "Direkt-Code erneuern?"

    fun copy(code: String, write: (String, String) -> Unit) = write("Direkt-Code", code)
}

internal class DeviceCardActions(
    val rename: () -> Unit,
    val setOnline: (Boolean) -> Unit,
    val reconnect: () -> Unit,
    val makeDiscoverable: () -> Unit,
    val stopDiscoverable: (offerId: String) -> Unit,
    val copyDirectCode: (String) -> Unit,
    /** Direct code reachable (`true`) or not for new contacts until the worker restarts. */
    val setDirectOnline: (Boolean) -> Unit,
    /** „Direkt-Code erneuern…“ (asks first). */
    val renewCode: () -> Unit,
    val setLanPresence: (Boolean) -> Unit,
    /** The preset key the Direct code gives from now on; `null` removes the code's rights (the device waits). */
    val setCodeRights: (String?) -> Unit = {},
)

/**
 * Card "Dieses Gerät" (spec F18): name ✎, Online/Offline/Relay (or "Nur LAN" without server),
 * online switch, [Erneut verbinden], [Suchbar machen] or the running offer with a countdown, and
 * the Direct code for "Direkt-Code hinzufügen" on other devices.
 */
@Composable
internal fun ThisDeviceCard(
    status: ShareStatus,
    nowMs: Long,
    actions: DeviceCardActions,
    modifier: Modifier = Modifier,
    serverInfo: ShareServerInfo? = null,
    presets: List<RightsPresetInfo> = RightsPresets.builtIn(),
) {
    val identity = status.identity
    Card(modifier.fillMaxWidth()) {
        Column(Modifier.padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(Modifier.padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                SeIcon(R.drawable.ic_device, contentDescription = null)
                Text(
                    identity.deviceName.ifBlank { "Dieses Gerät" },
                    style = MaterialTheme.typography.titleLarge,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f).padding(start = 12.dp),
                )
                IconButton(onClick = actions.rename) { SeIcon(R.drawable.ic_rename, contentDescription = "Namen ändern") }
            }
            val inset = Modifier.padding(horizontal = 16.dp)
            Text(onlineText(status), style = MaterialTheme.typography.titleSmall, color = onlineColor(status), modifier = inset)
            Text(
                shareServerLabel(status.server),
                style = MaterialTheme.typography.bodySmall,
                modifier = inset,
            )
            serverInfo?.takeIf { it.server == status.server.orEmpty() }?.let { info ->
                Text(
                    when (info.security) {
                        "encrypted" -> "Verschlüsselt · ${info.summary}"
                        "plaintext" -> "⚠ Unverschlüsselt · ${info.summary}"
                        else -> "Nur LAN"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = if (info.security == "plaintext") MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = inset,
                )
            }
            status.serverQad?.takeIf { it.line.isNotBlank() }?.let { qad ->
                val blocked = qad.ipv4 == "unreachable" || qad.ipv6 == "unreachable"
                Text(
                    qad.line,
                    style = MaterialTheme.typography.bodySmall,
                    color = if (blocked) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = inset,
                )
            }
            if (status.lanPresence.isNotBlank()) {
                Text(if (status.lanPresenceEnabled) "Erkennung im lokalen Netz eingeschaltet" else "Erkennung im lokalen Netz ausgeschaltet", style = MaterialTheme.typography.bodySmall, modifier = inset)
                Column(inset) { IdentityDiagnostic("LAN: ${status.lanPresence}\nGerät: ${status.identity.deviceId}") }
            }
            status.rdpSetup?.takeIf { it.isNotBlank() }?.let {
                Text(it, style = MaterialTheme.typography.bodySmall, modifier = inset)
            }
            status.lastError?.takeIf { it.isNotBlank() }?.let {
                Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error, modifier = inset)
            }
            ToggleSetting("Online", status.running, actions.setOnline)
            ToggleSetting("Gekoppelte Geräte im lokalen Netz finden", status.lanPresenceEnabled, actions.setLanPresence)
            if (status.running && status.server != null && !status.connected) {
                OutlinedButton(onClick = actions.reconnect, modifier = inset) { Text("Erneut verbinden") }
            }
            val offer = status.discovery.offer
            if (offer != null) {
                val left = ((offer.untilMs - nowMs) / 1000).coerceAtLeast(0)
                Text(
                    "Suchbar als „${offer.alias}“ – noch %d:%02d".format(left / 60, left % 60),
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = inset,
                )
                Text(
                    offerRightsText(offer.rights, room = offer.target != SHARE_DIRECT),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = inset,
                )
                RenewedOfferNotice(offer, inset)
                OutlinedButton(onClick = { actions.stopDiscoverable(offer.offerId) }, modifier = inset) { Text("Suchbar beenden") }
            } else {
                status.discovery.renewalWaiting?.let { waiting ->
                    RenewalWaitingNotice(waiting, nowMs, inset) { actions.stopDiscoverable(waiting.replaces) }
                }
                Button(onClick = actions.makeDiscoverable, modifier = inset) { Text("Suchbar machen") }
            }
            if (identity.directCode.isNotBlank()) {
                TextButton(onClick = { actions.copyDirectCode(identity.directCode) }, modifier = Modifier.padding(start = 4.dp)) {
                    Text(DirectCodeText.COPY)
                }
            }
            Text(
                "Direkt-Code für neue Kontakte (bis zum nächsten Start des Share-Dienstes):",
                style = MaterialTheme.typography.bodySmall,
                modifier = inset,
            )
            status.codeRenewal?.let { renewal ->
                ThisDeviceRenewal(renewal, inset)
            }
            FlowRow(Modifier.padding(start = 4.dp)) {
                TextButton(onClick = { actions.setDirectOnline(true) }) { Text("Erreichbar") }
                TextButton(onClick = { actions.setDirectOnline(false) }) { Text("Nicht erreichbar") }
                TextButton(onClick = actions.renewCode) { Text("Direkt-Code erneuern…") }
            }
            CodeRightsLine(status.codeRights, presets, enabled = true, onSelect = actions.setCodeRights, modifier = inset)
            if (identity.fingerprint.isNotBlank()) {
                Text(
                    "Fingerabdruck: ${identity.fingerprint}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = inset,
                )
            }
        }
    }
}

/**
 * E49: an offer the worker published again after too many failed PIN attempts: the hint that someone
 * may have been guessing, and the new PIN to read out; the texts come from the worker.
 */
@Composable
internal fun RenewedOfferNotice(offer: DiscoveryOffer, modifier: Modifier = Modifier) {
    if (!offer.renewedAfterFailedAttempts) return
    offer.hint?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error, modifier = modifier) }
    offer.pin?.let { Text("Neue PIN: $it", style = MaterialTheme.typography.titleMedium, modifier = modifier) }
}

/**
 * E49: an offer that ended after too many failed PIN attempts waits for its renewal with a new PIN;
 * the seconds until then, and „Nicht erneuern“, which stops the replaced offer so none follows.
 */
@Composable
internal fun RenewalWaitingNotice(waiting: RenewalWaiting, nowMs: Long, modifier: Modifier = Modifier, onStop: () -> Unit) {
    val left = ((waiting.dueMs - nowMs) / 1000).coerceAtLeast(0)
    waiting.hint?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error, modifier = modifier) }
    Text("Neues Angebot mit neuer PIN in $left s", style = MaterialTheme.typography.bodyMedium, modifier = modifier)
    OutlinedButton(onClick = onStop, modifier = modifier) { Text("Nicht erneuern") }
}

/**
 * E17: "Code wird erneuert, n Geräte stehen aus", the pending devices, a waiting further renewal and
 * a failure of the renewal; the texts come from the worker (same wording as the desktop pages).
 */
@Composable
internal fun ThisDeviceRenewal(renewal: CodeRenewalInfo, modifier: Modifier = Modifier) {
    renewal.summary?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.primary, modifier = modifier) }
    renewal.namesLine?.let { Text(it, style = MaterialTheme.typography.bodySmall, modifier = modifier) }
    renewal.deferredText?.let { Text(it, style = MaterialTheme.typography.bodySmall, modifier = modifier) }
    renewal.errorText?.let {
        Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error, modifier = modifier)
    }
}

/** Offline / Nur LAN / Online / Online über Relay (spec F18 "Status Online/Offline/Relay"). */
internal fun onlineText(status: ShareStatus): String = when {
    !status.running -> "Offline"
    status.server == null -> "Online – nur LAN"
    status.connected -> "Online"
    else -> "Offline – Server nicht erreichbar"
}

@Composable
private fun onlineColor(status: ShareStatus) =
    if (status.running && (status.connected || status.server == null)) {
        MaterialTheme.colorScheme.primary
    } else {
        MaterialTheme.colorScheme.error
    }
