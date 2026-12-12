package app.smartexplorer.android.ui.sync

import app.smartexplorer.android.api.SyncPartners
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SyncPartnerMappingTest {
    @Test
    fun mapsCoordinatorViewAlreadyInvertedByBridgeWithoutLosingRestrictionsOrResults() {
        val reply = Json { ignoreUnknownKeys = true }.decodeFromString<SyncPartners>(
            """
            {"items":[{
              "deviceId":"peer","coordinator":"PC","id":"photos","epoch":"session","seq":5,
              "ownPlace":"/storage/Fotos","otherPlace":"Fotos auf PC","enabled":true,"running":false,
              "job":{"id":"photos","direction":"b2a","source":"/storage/Fotos","target":"Fotos auf PC"},
              "editRules":{"b2a":{
                "locked":{"source":"Nur auf PC änderbar."},
                "denied":{"direction":{"both":"Benötigt Schreibrecht auf Fotos auf PC."}}
              }},
              "pending":[{"request_id":"r1","action":{"kind":"run"}}],
              "results":[{"request_id":"r0","ok":false,"message":"PC ist pausiert"}]
            }]}
            """.trimIndent(),
        )
        val row = mapPartners(reply).single()
        assertEquals("Andere Seite → hier", row.direction)
        assertEquals("PC", row.partner.coordinator)
        assertEquals("/storage/Fotos", row.partner.ownPlace)
        val rules = row.rules("b2a")
        assertEquals("Nur auf PC änderbar.", rules.locked["source"])
        assertTrue(rules.denied.getValue("direction").getValue("both").contains("Schreibrecht"))
        assertEquals(listOf("Ausführen · r1"), row.pending)
        assertEquals(listOf("Abgelehnt · r0: PC ist pausiert"), row.results)
    }
}
