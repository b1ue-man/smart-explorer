package app.smartexplorer.android.api

import app.smartexplorer.android.core.Core
import app.smartexplorer.android.core.CoreException
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

// Named mask lists (`masks.list`, `masks.save`, `masks.delete`) backed by `crate::masks::MaskStore`.

@Serializable
data class MaskTolerance(
    /** `off`, `low`, `medium`, `high` or `custom`. */
    val level: String = "off",
    val trim: Int? = null,
    val innerTenths: Int? = null,
)

@Serializable
data class MaskEntry(
    val id: Long = 0,
    /** `literal`, `regex` or `fuzzy`. */
    val kind: String = "literal",
    val label: String = "",
    val caseSensitive: Boolean = false,
    val wholeWord: Boolean = false,
    val tolerance: MaskTolerance = MaskTolerance(),
    /** `default`, `on` or `off`. */
    val random: String = "default",
    val value: String? = null,
)

@Serializable
data class MaskNewEntry(
    val kind: String = "literal",
    val value: String,
    val label: String? = null,
    val caseSensitive: Boolean = false,
    val wholeWord: Boolean = false,
    val tolerance: MaskTolerance = MaskTolerance(),
    val random: String = "default",
)

@Serializable
data class MaskList(
    val id: Long,
    val name: String,
    val enabled: Boolean = true,
    val locked: Boolean = false,
    /** `allow` or `deny`. */
    val scopeMode: String = "allow",
    val scopes: List<String> = emptyList(),
    val scopePatterns: List<String> = emptyList(),
    val entries: List<MaskEntry> = emptyList(),
    val assignedValues: Int = 0,
)

@Serializable
data class MaskListInput(
    val id: Long? = null,
    val name: String,
    val enabled: Boolean? = null,
    val locked: Boolean? = null,
    val scopeMode: String? = null,
    val scopes: List<String>? = null,
    val scopePatterns: List<String>? = null,
    val addEntries: List<MaskNewEntry> = emptyList(),
    val removeEntryIds: List<Long> = emptyList(),
)

/** Suspending wrappers for `masks.*`; every call throws [CoreException] on errors. */
object MasksApi {
    suspend fun list(includeValues: Boolean = false): List<MaskList> =
        Core.request<List<MaskList>>(
            "masks.list",
            buildJsonObject { if (includeValues) put("includeValues", true) },
        )

    suspend fun save(input: MaskListInput, verifiedUser: Boolean = false): MaskList =
        Core.request<MaskList>(
            "masks.save",
            buildJsonObject {
                put("list", Core.json.encodeToJsonElement(input))
                if (verifiedUser) put("verifiedUser", true)
            },
        )

    suspend fun delete(id: Long, verifiedUser: Boolean = false) {
        Core.call(
            "masks.delete",
            buildJsonObject {
                put("id", id)
                if (verifiedUser) put("verifiedUser", true)
            },
        )
    }

    suspend fun deleteByName(name: String, verifiedUser: Boolean = false) {
        Core.call(
            "masks.delete",
            buildJsonObject {
                put("name", name)
                if (verifiedUser) put("verifiedUser", true)
            },
        )
    }
}
