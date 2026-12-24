package app.smartexplorer.android.api

import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreException
import app.smartexplorer.android.service.TaskKeeper
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

// Answers of api.md §5 (Share); field names exactly as the contract.

/** `ShareStatus.identity` */
@Serializable
data class ShareIdentityInfo(
    val deviceId: String = "",
    val deviceName: String = "",
    val fingerprint: String = "",
    val directCode: String = "",
)

/** A paired Direct device; [location] is its `share://` place. */
@Serializable
data class ShareDevice(
    val contactId: String,
    val name: String = "",
    val status: String = "",
    val statusText: String = "",
    val online: Boolean = false,
    val location: String = "",
    val lan: Boolean = false,
    val shareBack: Boolean = false,
    val write: Boolean? = null,
    /** Connect to this device automatically (desktop „Automatisch verbinden“). */
    val autoConnect: Boolean = true,
    /** Open its files once it is reachable. */
    val autoOpen: Boolean = false,
    /** Confirmed pins; a name never joins identities or policy sources. */
    val deviceId: String? = null,
    val publicKey: String? = null,
)

@Serializable
data class ShareMember(
    val deviceId: String,
    val name: String = "",
    val status: String = "",
    val location: String = "",
    val blocked: Boolean = false,
    val admission: String? = null,
    val publicKey: String? = null,
    val nodeId: String? = null,
    val fingerprint: String? = null,
)

@Serializable
data class ShareRoom(
    val profileId: String,
    val roomId: String = "",
    val name: String = "",
    val status: String = "",
    val autoJoin: Boolean = false,
    val location: String? = null,
    val members: List<ShareMember> = emptyList(),
    val policy: ShareRoomPolicy? = null,
)

/** api.md `Request` (named apart from `CoreEvent.ShareRequest`). */
@Serializable
data class ShareRequestInfo(
    val requestId: String,
    val contactId: String? = null,
    val name: String = "",
    val stateText: String = "",
    val canAccept: Boolean = false,
    val canReject: Boolean = false,
    val canRetry: Boolean = false,
    val canDelete: Boolean = false,
    val message: String? = null,
    val timeMs: Long = 0,
    /**
     * Fingerprint and device id of the asking device, to compare before accepting (like the
     * desktop). `null` from a bridge that does not name them: the dialog then says so.
     */
    val fingerprint: String? = null,
    val deviceId: String? = null,
)

/** A local folder this device offers. */
@Serializable
data class ShareExport(
    val label: String = "",
    val path: String,
    val access: String? = null,
    val allowSystemWrites: Boolean? = null,
)

/** Exports for Direct devices and per room (`rooms` keyed by room profile id). */
@Serializable
data class ShareExports(
    val direct: List<ShareExport> = emptyList(),
    val rooms: Map<String, List<ShareExport>> = emptyMap(),
)

/**
 * Own running offer; [target] is `direct` or a room profile id. [rights] are the rights a device
 * gets that pairs with the offer, as the worker holds them (so they are right after a restart of
 * the app too); `null`: the device connects without rights and waits for its confirmation, and a
 * room's rights are the room's own. [renewedAfterFailedAttempts]: the worker published this offer
 * again after too many failed PIN attempts; [hint] names it and [pin] is the new PIN to read out
 * (both `null` for an ordinary offer).
 */
@Serializable
data class DiscoveryOffer(
    val offerId: String,
    val target: String = SHARE_DIRECT,
    val alias: String = "",
    val untilMs: Long = 0,
    val rights: Rights? = null,
    val renewedAfterFailedAttempts: Boolean = false,
    val hint: String? = null,
    val pin: String? = null,
)

/** A device or room that is discoverable right now; [kind] `direct|room`. */
@Serializable
data class DiscoveryAdvert(
    val discoveryId: String,
    val kind: String = SHARE_DIRECT,
    val alias: String = "",
    val expiresMs: Long = 0,
    val compatible: Boolean = true,
)

/** Latest PIN pairing; [state] `running|done|failed|canceled`. */
@Serializable
data class DiscoveryExchange(
    val exchangeId: String,
    val state: String = "running",
    val message: String? = null,
)

/**
 * E49: an own offer that ended after too many failed PIN attempts and goes out again with a new PIN
 * at [dueMs], unless the person stops [replaces] first („Nicht erneuern“, [ShareApi.stopDiscoverable]).
 * [hint] is the worker's text; `null` from a core predating it.
 */
@Serializable
data class RenewalWaiting(
    val replaces: String,
    val alias: String = "",
    val dueMs: Long = 0,
    val hint: String? = null,
)

@Serializable
data class ShareDiscovery(
    val offer: DiscoveryOffer? = null,
    val renewalWaiting: RenewalWaiting? = null,
    val advertisements: List<DiscoveryAdvert> = emptyList(),
    val exchange: DiscoveryExchange? = null,
)

/** A removed Direct device that may be readmitted. */
@Serializable
data class RemovedDevice(val deviceId: String, val name: String = "")

/**
 * `ShareStatus.power`: idle mode of the Share server connection (spec A3, A7). [idleSupported]
 * `null` = not known yet (no server contact so far), `false` = the server lacks the idle mode.
 */
@Serializable
data class SharePower(
    val idleSupported: Boolean? = null,
    val idleActive: Boolean = false,
    val keepaliveSecs: Int? = null,
    val lastServerContactMs: Long? = null,
)

/** Result of `share.wake`: the connection works after the probe ([ok]); it had to be rebuilt ([reconnected]). */
@Serializable
data class ShareWake(
    val ok: Boolean = false,
    val reconnected: Boolean = false,
)

/**
 * `ShareStatus.codeRenewal` (E17): a running renewal of this device's Direct code. The worker's
 * texts [summary], [namesLine], [deferredText] and [errorText] are shown as they are, the same wording as the
 * desktop pages; the numbers are the ones `se share status --json` reports as `code_renewal`.
 */
@Serializable
data class CodeRenewalInfo(
    val active: Boolean = false,
    val generation: Long = 0,
    val pendingDevices: Int = 0,
    val legacyDevices: Int = 0,
    val pendingNames: List<String> = emptyList(),
    val pendingMore: Int = 0,
    val sinceMs: Long? = null,
    val deferred: Boolean = false,
    val error: String? = null,
    val errorText: String? = null,
    val summary: String? = null,
    val namesLine: String? = null,
    val deferredText: String? = null,
)

/** `share.status`: the poller's latest snapshot. */
@Serializable
data class ShareStatus(
    val running: Boolean = false,
    val connected: Boolean = false,
    val relayUrl: String? = null,
    val lastError: String? = null,
    /** `null` = no Share server configured (LAN only). */
    val server: String? = null,
    val lanPresence: String = "",
    /** The stored setting „Gekoppelte Geräte im lokalen Netz finden“ (default on). */
    val lanPresenceEnabled: Boolean = true,
    /** This device's Remote Desktop self-setup lines (`null` from older bridges). */
    val rdpSetup: String? = null,
    val identity: ShareIdentityInfo = ShareIdentityInfo(),
    val devices: List<ShareDevice> = emptyList(),
    /** This phone as exec host (ShareExecApi.kt). */
    val execProvider: ExecProviderInfo = ExecProviderInfo(),
    val execTargets: List<ExecTarget> = emptyList(),
    val rooms: List<ShareRoom> = emptyList(),
    val incoming: List<ShareRequestInfo> = emptyList(),
    val outgoing: List<ShareRequestInfo> = emptyList(),
    val exports: ShareExports = ShareExports(),
    val discovery: ShareDiscovery = ShareDiscovery(),
    val removedDevices: List<RemovedDevice> = emptyList(),
    val notices: List<String> = emptyList(),
    val power: SharePower = SharePower(),
    val connectionExports: ShareConnectionExports = ShareConnectionExports(),
    val writeGrants: List<ShareWriteGrant>? = null,
    val autoHomeMigrations: List<ShareHomeMigration> = emptyList(),
    /** Connections that wait for their rights („Rechte offen“, api.md §5.1). */
    val pendingRights: List<PendingRights> = emptyList(),
    /** The rights of the Direct code; `null`: a device that connects waits for a confirmation. */
    val codeRights: Rights? = null,
    /** A running Direct-code renewal; `null` without one (E17). */
    val codeRenewal: CodeRenewalInfo? = null,
    /** The Share server's QAD self-check while connected; `null` otherwise or from older bridges. */
    val serverQad: ShareServerQad? = null,
)

/** `share.status.serverQad`: is the server's address discovery (UDP 7842) reachable from outside? */
@Serializable
data class ShareServerQad(
    /** `reachable`, `unreachable`, `unknown` or `off`. */
    val ipv4: String = "unknown",
    val ipv6: String = "unknown",
    /** The line of `se share status`, e.g. „Server: QAD von außen erreichbar (UDP 7842; …)“. */
    val line: String = "",
)

/** `share.createRoom` */
@Serializable
data class RoomCreated(val profileId: String, val code: String)

/** Result of the `share.exec` task (output at most 1 MiB). */
@Serializable
data class ExecResult(
    val stdout: String = "",
    val stderr: String = "",
    val exitCode: Int? = null,
    val signal: Int? = null,
    val header: String? = null,
    val timedOut: Boolean = false,
    val truncated: Boolean = false,
)

/** Discovery target and export scope for "all Direct devices" (otherwise a room profile id). */
const val SHARE_DIRECT = "direct"

/** Arguments of `share.discoverable`. */
internal fun discoverableArgs(target: String, alias: String, pin: String, minutes: Int, allowWeakPin: Boolean, rights: RightsSelection?): JsonObject =
    buildJsonObject {
        put("target", target)
        put("alias", alias)
        put("pin", pin)
        put("minutes", minutes)
        put("allowWeakPin", allowWeakPin)
        rights?.addTo(this)
    }

/** Arguments of `share.decide`; the rights only count for an acceptance. */
internal fun decideArgs(requestId: String, accept: Boolean, rights: RightsSelection?): JsonObject = buildJsonObject {
    put("requestId", requestId)
    put("accept", accept)
    if (accept) rights?.addTo(this)
}

/** Arguments of `share.createRoom`. */
internal fun createRoomArgs(name: String, rights: RightsSelection?): JsonObject = buildJsonObject {
    put("name", name)
    rights?.addTo(this)
}

/** Suspending wrappers for api.md §5; every call throws [CoreException] on errors. */
object ShareApi {
    /** Exact policy sources for one pinned identity; never authorizes an operation. */
    suspend fun deviceRights(contactId: String? = null, deviceId: String? = null, publicKey: String? = null): JsonObject =
        Core.request("share.deviceRights", buildJsonObject {
            if (contactId != null) put("contactId", contactId) else {
                deviceId?.let { put("deviceId", it) }
                publicKey?.let { put("publicKey", it) }
            }
        })

    suspend fun status(): ShareStatus = Core.request<ShareStatus>("share.status")

    /** `true` while the Share page is visible: the core polls the worker faster. */
    suspend fun watch(active: Boolean) {
        Core.call("share.watch", buildJsonObject { put("active", active) })
    }

    /**
     * Probes the Share connection now (wake alarm, network change); [networkChanged] also lets the
     * endpoint re-check its paths. Returns when the probe ended (the core waits at most 12 s).
     */
    suspend fun wake(networkChanged: Boolean): ShareWake =
        Core.request<ShareWake>("share.wake", buildJsonObject { put("networkChanged", networkChanged) })

    /** Empty [server] removes the Share server (LAN only). */
    suspend fun setServer(server: String) = setServer(server, allowPlaintext = false)

    suspend fun setServer(server: String, allowPlaintext: Boolean) {
        ShareSecurityApi.setServer(server, allowPlaintext)
    }

    suspend fun setOnline(online: Boolean) {
        Core.call("share.setOnline", buildJsonObject { put("online", online) })
    }

    suspend fun setName(name: String) {
        Core.call("share.setName", buildJsonObject { put("name", name) })
    }

    /** [target] `direct` or a room profile id. */
    suspend fun discoverable(target: String, alias: String, pin: String, minutes: Int) =
        discoverable(target, alias, pin, minutes, allowWeakPin = false)

    /**
     * [rights] (only for `direct`) are the rights of the device that pairs with this offer, chosen
     * in advance; without them it waits for a confirmation („Rechte offen“).
     */
    suspend fun discoverable(target: String, alias: String, pin: String, minutes: Int, allowWeakPin: Boolean, rights: RightsSelection? = null) {
        Core.call("share.discoverable", discoverableArgs(target, alias, pin, minutes, allowWeakPin, rights))
    }

    suspend fun stopDiscoverable(offerId: String) {
        Core.call("share.stopDiscoverable", buildJsonObject { put("offerId", offerId) })
    }

    /** Results appear in `ShareStatus.discovery.advertisements`. */
    suspend fun discover() {
        Core.call("share.discover")
    }

    suspend fun connect(discoveryId: String, pin: String) = connect(discoveryId, pin, shareBack = false)

    suspend fun connect(discoveryId: String, pin: String, shareBack: Boolean) {
        Core.call(
            "share.connect",
            buildJsonObject {
                put("discoveryId", discoveryId)
                put("pin", pin)
                put("shareBack", shareBack)
            },
        )
    }

    suspend fun cancelConnect(exchangeId: String) {
        Core.call("share.cancelConnect", buildJsonObject { put("exchangeId", exchangeId) })
    }

    /** Adds a Direct device by its code; returns the contact id. */
    suspend fun addDirect(code: String, name: String): String = addDirect(code, name, shareBack = false)

    suspend fun addDirect(code: String, name: String, shareBack: Boolean): String = Core.request<ContactRef>(
        "share.addDirect",
        buildJsonObject {
            put("code", code)
            put("name", name)
            put("shareBack", shareBack)
        },
    ).contactId

    suspend fun removeDevice(contactId: String): EndpointRemoval =
        Core.request<EndpointRemoval>("share.removeDevice", buildJsonObject { put("contactId", contactId) })

    suspend fun readmit(deviceId: String) {
        Core.call("share.readmit", buildJsonObject { put("deviceId", deviceId) })
    }

    /** [rights] are what the room gives its members; without them the room waits for a confirmation. */
    suspend fun createRoom(name: String, rights: RightsSelection? = null): RoomCreated =
        Core.request<RoomCreated>("share.createRoom", createRoomArgs(name, rights))

    /** Returns the new room's profile id. */
    suspend fun joinRoom(code: String, name: String): String = Core.request<ProfileRef>(
        "share.joinRoom",
        buildJsonObject {
            put("code", code)
            put("name", name)
        },
    ).profileId

    /** Invite code of an existing room, `null` when none is available. */
    suspend fun roomCode(profileId: String): String? =
        Core.request<RoomCodeAnswer>("share.roomCode", profileArgs(profileId)).code

    suspend fun leaveRoom(profileId: String) {
        Core.call("share.leaveRoom", profileArgs(profileId))
    }

    suspend fun removeRoom(profileId: String): EndpointRemoval =
        Core.request<EndpointRemoval>("share.removeRoom", profileArgs(profileId))

    suspend fun requestAccess(contactId: String, message: String?) {
        Core.call(
            "share.requestAccess",
            buildJsonObject {
                put("contactId", contactId)
                put("message", message)
            },
        )
    }

    /**
     * [rights] (with [accept]) give the device exactly these rights with the acceptance; without
     * them the Direct code's rights apply, or the device waits for a confirmation.
     */
    suspend fun decide(requestId: String, accept: Boolean, rights: RightsSelection? = null) {
        Core.call("share.decide", decideArgs(requestId, accept, rights))
    }

    suspend fun retry(requestId: String) {
        Core.call("share.retry", buildJsonObject { put("requestId", requestId) })
    }

    suspend fun deleteRequest(requestId: String) {
        Core.call("share.deleteRequest", buildJsonObject { put("requestId", requestId) })
    }

    /** [scope] `direct` or a room profile id; [path] must be an existing local folder. */
    suspend fun addExport(scope: String, path: String, label: String?) {
        Core.call(
            "share.addExport",
            buildJsonObject {
                put("scope", scope)
                put("path", path)
                put("label", label)
            },
        )
    }

    suspend fun removeExport(scope: String, path: String) {
        Core.call(
            "share.removeExport",
            buildJsonObject {
                put("scope", scope)
                put("path", path)
            },
        )
    }

    /** Runs [command] on the device behind [location]; the task result is an [ExecResult]. */
    suspend fun exec(location: String, command: String, shell: Boolean, timeoutSecs: Int): String = Core.request<TaskId>(
        "share.exec",
        buildJsonObject {
            put("location", location); put("command", command); put("shell", shell); put("timeoutSecs", timeoutSecs)
        },
    ).taskId.also(TaskKeeper::keepCpuAwake)

    private fun profileArgs(profileId: String): JsonObject = buildJsonObject { put("profileId", profileId) }

    // Response shapes used only here (nested, so equally named helpers of other api files never clash).

    @Serializable
    private data class ContactRef(val contactId: String)

    @Serializable
    private data class ProfileRef(val profileId: String)

    @Serializable
    private data class RoomCodeAnswer(val code: String? = null)

    @Serializable
    private data class TaskId(val taskId: String)
}
