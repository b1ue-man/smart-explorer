package app.smartexplorer.android.api

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** Counterparts are listed separately from executable local SyncJobs. */
@Serializable
internal data class SyncPartners(
    val items: List<SyncPartner> = emptyList(),
    val brokenCount: Int = 0,
)

@Serializable
internal data class SyncPartner(
    val deviceId: String,
    val coordinator: String,
    val id: String,
    val epoch: String,
    val seq: JsonPrimitive,
    val receivedMs: Long = 0,
    val job: SyncJob? = null,
    val direction: String? = null,
    val viewError: String? = null,
    val ownPlace: String,
    val otherPlace: String,
    val enabled: Boolean,
    val running: Boolean,
    val hold: String? = null,
    val projectLock: String? = null,
    val canForget: Boolean = false,
    val hasCommands: Boolean = false,
    val block: JsonObject? = null,
    val displayBlock: JsonObject? = null,
    val confirmReason: String? = null,
    val last: SyncPartnerLast = SyncPartnerLast(),
    val pending: List<SyncPartnerPending> = emptyList(),
    val results: List<SyncPartnerResult> = emptyList(),
    val outboxError: String? = null,
    val editBasis: String? = null,
    val editRules: Map<String, SyncPartnerEditRules> = emptyMap(),
) {
    val key: String get() = "partner:$deviceId/$id"
}

@Serializable
internal data class SyncPartnerLast(
    val timeMs: Long = 0,
    val toOwn: Long = 0,
    val toOther: Long = 0,
    val deleted: Long = 0,
    val errors: Long = 0,
    val conflicts: Long = 0,
    val failure: String? = null,
)

@Serializable
internal data class SyncPartnerPending(
    val request_id: String,
    val action: JsonObject,
)

@Serializable
internal data class SyncPartnerResult(val request_id: String, val ok: Boolean, val message: String = "")

@Serializable
internal data class SyncPartnerEditRules(
    val locked: Map<String, String> = emptyMap(),
    val limits: Map<String, String> = emptyMap(),
    val denied: Map<String, Map<String, String>> = emptyMap(),
)

@Serializable
internal data class SyncPartnerChange(val key: String, val from: String, val to: String)

@Serializable
internal data class SyncPartnerPreview(
    val changes: List<SyncPartnerChange> = emptyList(),
    val errors: Map<String, String> = emptyMap(),
)

@Serializable
internal data class SyncPartnerForgotten(val message: String)

internal enum class SyncPartnerAction(val value: String) {
    Run("run"), Cancel("cancel"), Enable("enable"), Disable("disable"), Delete("delete"),
    Confirm("confirmBlock"), Edit("edit"),
}
