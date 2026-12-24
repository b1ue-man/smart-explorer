package app.smartexplorer.android.core

import java.nio.file.Files
import javax.crypto.KeyGenerator
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** `R2-4-019`: first-start readback failure cleans up and self-heals without ever deleting an existing key file. */
class SecretsKeyTest {
    private fun generateAes256Key() = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

    @Test
    fun reviewR24019SelfHealsAfterTransientFirstReadbackFailureAndPreservesExistingStore() {
        val dir = Files.createTempDirectory("se-secrets-key-test").toFile()
        try {
            val file = dir.resolve("secrets-key-v2.bin")
            val stage = dir.resolve("secrets-key-v2.bin.tmp")
            val wrapping = generateAes256Key()

            var failedFirstCreate = false
            try {
                SecretsKey.loadWithKey(
                    file = file,
                    wrappingKeyProvider = { wrapping },
                    unwrapForReadback = { _, _ -> throw IllegalStateException("transient keystore readback hiccup") },
                )
            } catch (_: IllegalStateException) {
                failedFirstCreate = true
            }
            assertTrue(failedFirstCreate)
            assertFalse("broken initial file must not remain on disk", file.exists())
            assertFalse("staging file must be cleaned up", stage.exists())

            // Immediate retry succeeds cleanly and persists a valid wrapped key.
            val created = SecretsKey.loadWithKey(
                file = file,
                wrappingKeyProvider = { create ->
                    assertTrue(create)
                    wrapping
                },
            )
            assertTrue(file.isFile)
            assertEquals32Bytes(created)

            // Subsequent load reads the exact same 32-byte key.
            val reloaded = SecretsKey.loadWithKey(
                file = file,
                wrappingKeyProvider = { create ->
                    assertFalse(create)
                    wrapping
                },
            )
            assertArrayEquals(created, reloaded)

            // A pre-existing key file that fails to unwrap with another key is NEVER deleted.
            val wrongKey = generateAes256Key()
            var unwrapFailed = false
            try {
                SecretsKey.loadWithKey(file = file, wrappingKeyProvider = { wrongKey })
            } catch (_: Exception) {
                unwrapFailed = true
            }
            assertTrue(unwrapFailed)
            assertTrue("pre-existing wrapped key file must never be deleted on unwrap error", file.isFile)
            assertArrayEquals(created, SecretsKey.loadWithKey(file = file, wrappingKeyProvider = { wrapping }))
        } finally {
            dir.deleteRecursively()
        }
    }

    private fun assertEquals32Bytes(bytes: ByteArray) {
        assertTrue("expected 32-byte data key, got ${bytes.size}", bytes.size == 32)
        assertTrue("expected non-zero random key material", bytes.any { it.toInt() != 0 })
    }
}
