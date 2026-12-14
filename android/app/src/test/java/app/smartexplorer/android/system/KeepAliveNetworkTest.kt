package app.smartexplorer.android.system

import java.net.InetAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Test

class KeepAliveNetworkTest {
    @Test
    fun keepalive_task_android_ipv6_privacy_rotation_keeps_network_stable() {
        val privA = InetAddress.getByName("2001:db8:1234:5678:aaaa:bbbb:cccc:dddd")
        val privB = InetAddress.getByName("2001:db8:1234:5678:1111:2222:3333:4444")
        val otherPrefix = InetAddress.getByName("2001:db8:1234:9999:1111:2222:3333:4444")
        val linkLocal = InetAddress.getByName("fe80::1234:5678:9abc:def0")
        val v4A = InetAddress.getByName("192.168.178.42")
        val v4B = InetAddress.getByName("192.168.178.99")

        assertEquals(
            KeepAliveNetwork.normalizeAddress(privA, 64),
            KeepAliveNetwork.normalizeAddress(privB, 64),
        )
        assertNotEquals(
            KeepAliveNetwork.normalizeAddress(privA, 64),
            KeepAliveNetwork.normalizeAddress(otherPrefix, 64),
        )
        assertNull(KeepAliveNetwork.normalizeAddress(linkLocal, 64))
        assertEquals("192.168.178.42/24", KeepAliveNetwork.normalizeAddress(v4A, 24))
        assertNotEquals(
            KeepAliveNetwork.normalizeAddress(v4A, 24),
            KeepAliveNetwork.normalizeAddress(v4B, 24),
        )
    }
}
