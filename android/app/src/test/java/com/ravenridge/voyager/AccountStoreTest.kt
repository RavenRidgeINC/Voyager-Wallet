package com.ravenridge.voyager

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import java.security.ProviderException
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue

/** The number of an account. It is all that tells two apart if they have the same name and no address. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AccountStoreTest {
    private lateinit var file: File
    private val keys = TestAccountKeys()
    private val store get() = AccountStore(file, keys)
    private val sealedFile get() = File(file.parentFile, "accounts.v2")
    private fun account(id: String, number: String = "") = """{"id":"$id","name":"Main","network":"monero"$number}"""
    private fun numbers() = store.read().map { it.id to it.number }

    @Test
    fun ciphertextAndKeyLossNeverFallBackToLegacyAccounts() {
        val original = """{"version":1,"accounts":[${account("a")}]}"""
        file.writeText(original)
        assertEquals("a", store.read().single().id)
        assertFalse(file.exists())
        val first = sealedFile.readBytes()
        assertFalse(String(first).contains("Main"))
        store.change { it }
        val second = sealedFile.readBytes()
        assertFalse(first.contentEquals(second))
        file.writeText(original)
        for (offset in listOf(0, 16, second.lastIndex)) {
            val bad = second.clone()
            bad[offset] = (bad[offset].toInt() xor 1).toByte()
            sealedFile.writeBytes(bad)
            assertThrows(WalletException::class.java) { store.read() }
            assertThrows(WalletException::class.java) { store.change { emptyList() } }
            assertTrue(bad.contentEquals(sealedFile.readBytes()))
        }
        sealedFile.writeBytes(second)
        keys.delete()
        assertThrows(WalletException::class.java) { store.read() }
        assertTrue(keys.existing() == null)
        keys.create()
        assertThrows(WalletException::class.java) { store.read() }
        store.forget()
        assertTrue(keys.existing() == null)
        assertFalse(file.exists() || sealedFile.exists())
    }

    @Test
    fun failedMigrationPreservesTheOnlyReadableCopy() {
        val original = """{"version":1,"accounts":[${account("a")}]}"""
        file.writeText(original)
        keys.unavailable = true
        assertThrows(WalletException::class.java) { store.read() }
        assertFalse(sealedFile.exists())
        assertEquals(original, file.readText())
        keys.unavailable = false
        assertEquals("a", store.read().single().id)
        assertFalse(file.exists())
    }

    @Test
    fun emptyLegacyListMigratesAndStartsNumberingAtOne() {
        file.writeText("""{"version":1,"accounts":[]}""")
        assertTrue(store.read().isEmpty())
        assertFalse(file.exists())
        assertTrue(sealedFile.exists())
        assertTrue(store.read().isEmpty())
        assertEquals(1, store.change { listOf(Account("a", "Main", Network.MONERO)) }.single().number)
    }

    @Before
    fun begin() {
        file = File(RuntimeEnvironment.getApplication().noBackupFilesDir.apply { mkdirs() }, "accounts.json")
    }

    @Test
    fun `accounts saved without a number get one once`() {
        file.writeText("""{"version":1,"accounts":[${account("a")},${account("b", ""","number":4""")},${account("c")}]}""")
        val expected = listOf("a" to 5, "b" to 4, "c" to 6)
        assertEquals(expected, numbers())
        assertEquals(6, JSONObject(keys.savedText(file)).getInt("last_number"))
        store.change { it.reversed() }
        assertEquals(expected.reversed(), numbers())
    }

    @Test
    fun `no number is given twice, also not that of a removed account`() {
        fun add(id: String) { store.change { listOf(Account(id, "Main", Network.MONERO)) + it } }
        for (id in listOf("a", "b", "c")) add(id)
        assertEquals(listOf("c" to 3, "b" to 2, "a" to 1), numbers())
        store.change { emptyList() }
        add("d")
        assertEquals(listOf("d" to 4), numbers())
    }

    @Test
    fun `a file with wrong numbers is refused and left alone`() {
        fun last(number: String) = """{"version":1,"last_number":$number,"accounts":[${account("a", ""","number":2""")}]}"""
        val wrong = listOf("0", "-1", "1.5", "\"1\"", "null", "2147483648", "2").map {
            """{"version":1,"accounts":[${account("a", ""","number":2""")},${account("b", ""","number":$it""")}]}"""
        } + last("0") + last("1") + last("\"2\"")
        for (text in wrong) {
            file.writeText(text)
            assertThrows(text, WalletException::class.java) { store.read() }
            assertThrows(text, WalletException::class.java) { store.change { emptyList() } }
            assertEquals(text, file.readText())
        }
        file.writeText(last("2"))
        assertEquals(listOf("a" to 2), numbers())
    }
}

/** Robolectric has no Android Keystore. Only test sources can supply this in-memory key. */
internal class TestAccountKeys : AccountKeys {
    var unavailable = false
    var deletionUnavailable = false
    private var key: SecretKey? = null
    override fun existing() = key
    override fun create(): SecretKey {
        if (unavailable) throw ProviderException("Test provider unavailable")
        return KeyGenerator.getInstance("AES").apply { init(256) }.generateKey().also { key = it }
    }
    override fun delete() {
        if (deletionUnavailable) throw ProviderException("Test provider unavailable")
        key = null
    }
    fun savedText(legacy: File) = String(AccountProtection(this).open(File(legacy.parentFile, "accounts.v2").readBytes()))
}
