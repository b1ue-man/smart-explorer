package app.smartexplorer.android.service

import app.smartexplorer.android.api.AccessApproval
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** One notification per requesting device, announcing its number of open questions (E28, M32). */
class AccessApprovalGroupingTest {
    private fun question(number: Int, device: String) =
        AccessApproval(id = "%032x".format(number), deviceId = device, deviceName = "Gerät $device")

    @Test
    fun rueckfragenTaskTenQuestionsOfOneDeviceAreOneNotificationWithTen() {
        val groups = deviceApprovalGroups((1..10).map { question(it, "dev-a") })
        assertEquals(1, groups.size)
        assertEquals(10, groups.single().count)
    }

    @Test
    fun rueckfragenTaskQuestionsOfTwoDevicesAreTwoNotifications() {
        val questions = (1..3).map { question(it, "dev-a") } + (4..5).map { question(it, "dev-b") }
        val groups = deviceApprovalGroups(questions)
        assertEquals(listOf("dev-a", "dev-b"), groups.map { it.key })
        assertEquals(listOf(3, 2), groups.map { it.count })
    }

    @Test
    fun reviewR24021SingleAndGroupedApprovalsSkipRepostOnlyWhenIdsAndPermissionUnchanged() {
        // Single open question (count == 1): skips 5-second notify churn while IDs and permission match.
        assertTrue(shouldSkipApprovalPost(setOf("q1"), setOf("q1"), canPostNotifications = true))
        assertFalse(shouldSkipApprovalPost(null, setOf("q1"), canPostNotifications = true))
        assertFalse(shouldSkipApprovalPost(setOf("q1"), setOf("q2"), canPostNotifications = true))

        // Grouped questions (count == 2): replacing one ID with a new ID (same count!) must NOT skip.
        assertTrue(shouldSkipApprovalPost(setOf("q1", "q2"), setOf("q2", "q1"), canPostNotifications = true))
        assertFalse(shouldSkipApprovalPost(setOf("q1", "q2"), setOf("q2", "q3"), canPostNotifications = true))

        // Revoked notification permission must never report an unchanged active notification.
        assertFalse(shouldSkipApprovalPost(setOf("q1"), setOf("q1"), canPostNotifications = false))
    }
}
