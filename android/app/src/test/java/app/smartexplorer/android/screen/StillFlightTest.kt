package app.smartexplorer.android.screen

import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** `R2-4-009` and `R2-4-021`: single-completion lease cleanup in [StillFlight] and [AppLaunch] dialog guard. */
class StillFlightTest {
    @Test
    fun reviewR24009StillFlightReleasesLeasesOnceOnAbortAndTransfersSoftwareLeaseOnSuccess() {
        val hwCloses = AtomicInteger(0)
        val swCloses = AtomicInteger(0)
        val cleanups = AtomicInteger(0)
        val callbacks = mutableListOf<String?>()

        val aborted = StillFlight<String>(
            hardware = AutoCloseable { hwCloses.incrementAndGet() },
            software = AutoCloseable { swCloses.incrementAndGet() },
            done = { callbacks += it },
        )
        aborted.attachCleanup { cleanups.incrementAndGet() }
        assertTrue(aborted.abort())
        assertFalse(aborted.abort())
        assertFalse(aborted.complete { "late" to true })
        assertEquals(1, cleanups.get())
        assertEquals(1, swCloses.get())
        assertEquals(1, hwCloses.get())
        assertEquals(1, callbacks.size)
        assertNull(callbacks.single())

        // Successful frame delivery transfers the software lease (`transferred = true`) and still closes hardware.
        val hwOk = AtomicInteger(0)
        val swOk = AtomicInteger(0)
        val okCallbacks = mutableListOf<String?>()
        val succeeded = StillFlight<String>(
            hardware = AutoCloseable { hwOk.incrementAndGet() },
            software = AutoCloseable { swOk.incrementAndGet() },
            done = { okCallbacks += it },
        )
        assertTrue(succeeded.complete { "still-frame" to true })
        assertFalse(succeeded.abort())
        assertEquals(0, swOk.get())
        assertEquals(1, hwOk.get())
        assertEquals(listOf("still-frame"), okCallbacks)
    }

    @Test
    fun reviewR24021AppLaunchConsentLifecycleGuard() {
        assertTrue(AppLaunch.canShowConsentDialog(isFinishing = false, isDestroyed = false))
        assertFalse(AppLaunch.canShowConsentDialog(isFinishing = true, isDestroyed = false))
        assertFalse(AppLaunch.canShowConsentDialog(isFinishing = false, isDestroyed = true))
        assertFalse(AppLaunch.canShowConsentDialog(isFinishing = true, isDestroyed = true))
    }
}
