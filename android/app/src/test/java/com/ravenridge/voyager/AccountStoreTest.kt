package com.ravenridge.voyager

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.security.ProviderException
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/** Storage rules for wallets, migration from version 1, validation, limits and numbering. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AccountStoreTest {
    private lateinit var file: File
    private val keys = TestAccountKeys()
    private val store get() = AccountStore(file, keys)
    private val sealedFile get() = File(file.parentFile, "accounts.v2")
    private val ones = "0x" + "1".repeat(40)
    private val btc = "1BitcoinEaterAddressDontSendf59kuE"

    private fun account(id: String, number: String = "", network: String = "monero", name: String = "Main", extra: String = "") =
        """{"id":"$id","name":"$name","network":"$network"$number$extra}"""

    private fun walletJson(id: String, name: String, accounts: String) =
        """{"id":"$id","name":"$name","accounts":[$accounts]}"""

    private fun v2(wallets: String, active: String, last: String = "0") =
        """{"version":2,"last_number":$last,"active_wallet":"$active","wallets":[$wallets]}"""

    private fun numbers() = store.read().allAccounts.map { it.id to it.number }

    @Before
    fun begin() {
        file = File(RuntimeEnvironment.getApplication().noBackupFilesDir.apply { mkdirs() }, "accounts.json")
        file.delete()
        sealedFile.delete()
        keys.unavailable = false
        keys.deletionUnavailable = false
        keys.delete()
    }

    @Test
    fun ciphertextAndKeyLossNeverFallBackToLegacyAccounts() {
        val original = """{"version":1,"accounts":[${account("a")}]}"""
        file.writeText(original)
        assertEquals("a", store.read().active.accounts.single().id)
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
            assertThrows(WalletException::class.java) { store.change { it.copy(wallets = emptyList()) } }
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
        assertEquals("a", store.read().active.accounts.single().id)
        assertFalse(file.exists())
    }

    @Test
    fun emptyLegacyListMigratesAndStartsNumberingAtOne() {
        file.writeText("""{"version":1,"accounts":[]}""")
        val book = store.read()
        assertEquals(1, book.wallets.size)
        assertEquals(DEFAULT_WALLET_NAME, book.active.name)
        assertTrue(book.active.accounts.isEmpty())
        assertFalse(file.exists())
        assertTrue(sealedFile.exists())
        val saved = JSONObject(keys.savedText(file))
        assertEquals(2, saved.getInt("version"))
        assertEquals(book.activeId, saved.getString("active_wallet"))
        assertFalse(saved.has("mode"))
        assertFalse(saved.getJSONArray("wallets").getJSONObject(0).has("online"))
        val updated = store.change { current ->
            current.replaceWallet(current.activeId) { it.copy(accounts = listOf(Account("a", "Main", Network.MONERO))) }
        }
        assertEquals(1, updated.active.accounts.single().number)
    }

    @Test
    fun `version 1 with every kind of account migrates from plain and encrypted files`() {
        val futureAt = 4_102_444_800L
        val accounts = JSONArray().apply {
            put(JSONObject().put("id", "a1").put("name", "Ether\u200B").put("network", "ethereum").put("address", ones).put("number", 2)
                .put("balance", Snapshot(Network.ETHEREUM, 1_700_000_000, listOf(Balance("ETH", "1.5"), Balance("USDC", "0"))).toJson()))
            put(JSONObject().put("id", "a2").put("name", "Base").put("network", "base").put("address", ones))
            put(JSONObject().put("id", "a3").put("name", "Bitcoin").put("network", "bitcoin").put("number", 7)
                .put("balance", Snapshot(Network.BITCOIN, futureAt, listOf(Balance("BTC", "0.00000001"))).toJson()))
            put(JSONObject().put("id", "a4").put("name", "Monero").put("network", "monero")
                .put("balance", Snapshot(Network.MONERO, 1_700_000_001, listOf(Balance("XMR total", "2.5"), Balance("XMR unlocked", "2"))).toJson()))
            put(JSONObject().put("id", "a5").put("name", "Near").put("network", "near").put("address", "sample-friend.near")
                .put("balance", Snapshot(Network.NEAR, 1_700_000_002, listOf(Balance("NEAR", "10"), Balance("NEAR locked", "4"))).toJson()))
            put(JSONObject().put("id", "a6").put("name", "Poly").put("network", "polygon").put("address", ones)
                .put("balance", Snapshot(Network.POLYGON, 1_700_000_003, listOf(Balance("POL", "9007199254740993.000000000000000001"), Balance("USDC", "0"))).toJson()))
            put(JSONObject().put("id", "a7").put("name", "Arb").put("network", "arbitrum").put("address", ones))
            put(JSONObject().put("id", "a8").put("name", "Opt").put("network", "optimism").put("address", ones))
            put(JSONObject().put("id", "a9").put("name", "Sol").put("network", "solana").put("address", "11111111111111111111111111111111"))
            put(JSONObject().put("id", "a10").put("name", "NoAddr").put("network", "bitcoin"))
        }
        val legacyV1 = JSONObject().put("version", 1).put("last_number", 9).put("accounts", accounts).toString()

        // 1) Plain legacy file
        file.writeText(legacyV1)
        val fromPlain = store.read()
        assertEquals(1, fromPlain.wallets.size)
        assertEquals(DEFAULT_WALLET_NAME, fromPlain.active.name)
        assertEquals(10, fromPlain.active.accounts.size)
        assertEquals("Ether", fromPlain.active.accounts[0].name)
        assertEquals(2, fromPlain.active.accounts[0].number)
        assertEquals(10, fromPlain.active.accounts[1].number)
        assertEquals(7, fromPlain.active.accounts[2].number)
        assertEquals(futureAt, fromPlain.active.accounts[2].snapshot!!.observedAt)
        assertEquals("XMR unlocked", fromPlain.active.accounts[3].snapshot!!.balances[1].symbol)
        assertEquals("NEAR locked", fromPlain.active.accounts[4].snapshot!!.balances[1].symbol)
        assertEquals("9007199254740993.000000000000000001", fromPlain.active.accounts[5].snapshot!!.balances[0].amount)
        assertEquals(2, JSONObject(keys.savedText(file)).getInt("version"))
        assertEquals(17, JSONObject(keys.savedText(file)).getInt("last_number"))
        assertFalse(file.exists())

        // 2) Encrypted accounts.v2 holding version 1
        val encryptedV1 = AccountProtection(keys).seal(legacyV1.toByteArray())
        sealedFile.writeBytes(encryptedV1)
        assertEquals(10, store.read().active.accounts.size)
        val reencrypted = JSONObject(keys.savedText(file))
        assertEquals(2, reencrypted.getInt("version"))
        assertEquals(1, reencrypted.getJSONArray("wallets").length())
        assertEquals(DEFAULT_WALLET_NAME, reencrypted.getJSONArray("wallets").getJSONObject(0).getString("name"))
    }

    @Test
    fun `accounts saved without a number get one once`() {
        file.writeText("""{"version":1,"accounts":[${account("a")},${account("b", ""","number":4""")},${account("c")}]}""")
        val expected = listOf("a" to 5, "b" to 4, "c" to 6)
        assertEquals(expected, numbers())
        assertEquals(6, JSONObject(keys.savedText(file)).getInt("last_number"))
        store.change { current ->
            current.replaceWallet(current.activeId) { it.copy(accounts = it.accounts.reversed()) }
        }
        assertEquals(expected.reversed(), numbers())
    }

    @Test
    fun `no number is given twice, also across wallets and after removing a wallet`() {
        val w1 = store.read().activeId
        val w2 = "00000000-0000-0000-0000-000000000002"
        fun add(walletId: String, id: String) {
            store.change { current ->
                current.replaceWallet(walletId) { it.copy(accounts = listOf(Account(id, "Main", Network.MONERO)) + it.accounts) }
            }
        }
        store.change { current -> current.copy(wallets = current.wallets + Wallet(w2, "Second")) }
        add(w1, "a")
        add(w2, "b")
        add(w2, "c")
        assertEquals(listOf("a" to 1, "c" to 3, "b" to 2), numbers())
        store.change { current -> current.copy(wallets = current.wallets.filterNot { it.id == w2 }, activeId = w1) }
        add(w1, "d")
        assertEquals(listOf("d" to 4, "a" to 1), numbers())
    }

    @Test
    fun `active wallet persists across reads`() {
        val w1 = store.read().activeId
        val w2 = "00000000-0000-0000-0000-000000000002"
        store.change { current ->
            current.copy(wallets = current.wallets + Wallet(w2, "Savings"), activeId = w2)
        }
        assertEquals(w2, store.read().activeId)
        assertEquals("Savings", store.read().active.name)
        assertTrue(w1 != store.read().activeId)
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
            assertThrows(text, WalletException::class.java) { store.change { it } }
            assertEquals(text, file.readText())
        }
        file.writeText(last("2"))
        assertEquals(listOf("a" to 2), numbers())
    }

    @Test
    fun `damaged version 2 data is refused and left untouched`() {
        val w1 = "00000000-0000-0000-0000-000000000001"
        val w2 = "00000000-0000-0000-0000-000000000002"
        val twentyOneWallets = (1..21).joinToString(",") { i ->
            walletJson(i.toString(16), "W$i", "")
        }
        val accounts50 = (1..50).joinToString(",") { i -> account("a$i", ""","number":$i""") }
        val accounts51 = (51..101).joinToString(",") { i -> account("a$i", ""","number":$i""") }
        val badFiles = listOf(
            "",
            "not json",
            """{"version":0,"wallets":[]}""",
            """{"version":3,"last_number":0,"active_wallet":"$w1","wallets":[${walletJson(w1, "My wallet", "")}]}""",
            """{"version":"2","last_number":0,"active_wallet":"$w1","wallets":[${walletJson(w1, "My wallet", "")}]}""",
            """{"version":2.5,"last_number":0,"active_wallet":"$w1","wallets":[${walletJson(w1, "My wallet", "")}]}""",
            """{"version":2,"accounts":[]}""",
            v2("", w1),
            v2(twentyOneWallets, "1", "0"),
            v2(walletJson(w1, "My wallet", ""), w2),
            v2(walletJson(w1, "My wallet", ""), "123").replace(""""active_wallet":"123"""", """"active_wallet":123"""),
            """{"version":2,"active_wallet":"$w1","wallets":[${walletJson(w1, "My wallet", "")}]}""",
            v2(walletJson(w1, "My wallet", account("a1", ""","number":3""")), w1, "2"),
            v2(walletJson(w1, "My wallet", ""), w1, "\"0\""),
            v2(walletJson(w1, "My wallet", "") + "," + walletJson(w1, "Other", ""), w1),
            v2(walletJson("bad id!", "My wallet", ""), "bad id!"),
            v2(walletJson(w1, "   ", ""), w1),
            v2(walletJson(w1, "x".repeat(MAX_NAME + 1), ""), w1),
            v2(walletJson(w1, "\u200B", ""), w1),
            v2(walletJson(w1, "My\nwallet", ""), w1),
            v2(walletJson(w1, "One", account("a1", ""","number":1""")) + "," + walletJson(w2, "Two", account("a1", ""","number":2""")), w1, "2"),
            v2(walletJson(w1, "One", account("a1", ""","number":1""")) + "," + walletJson(w2, "Two", account("a2", ""","number":1""")), w1, "1"),
            v2(walletJson(w1, "One", accounts50) + "," + walletJson(w2, "Two", accounts51), w1, "101"),
            v2(walletJson(w1, "One", "") + "," + walletJson(w2, "Two", account("a1", network = "bitcoin", extra = ""","address":"${btc.replace("Eater", "Eaten")}"""")), w1, "0"),
        )
        for (bad in badFiles) {
            val sealed = AccountProtection(keys).seal(bad.toByteArray())
            sealedFile.writeBytes(sealed)
            assertThrows(bad, WalletException::class.java) { store.read() }
            assertThrows(bad, WalletException::class.java) { store.change { it } }
            assertTrue(bad, sealed.contentEquals(sealedFile.readBytes()))
        }
    }

    @Test
    fun `wallet and account limits allow the exact maximum`() {
        val wallets = (1..MAX_WALLETS).map { i -> Wallet(i.toString(16), "W$i") }
        val maxWalletsJson = v2(
            wallets.joinToString(",") { walletJson(it.id, it.name, "") },
            wallets.first().id,
            "0",
        )
        sealedFile.writeBytes(AccountProtection(keys).seal(maxWalletsJson.toByteArray()))
        assertEquals(MAX_WALLETS, store.read().wallets.size)

        val fifty1 = (1..50).map { i -> account("a$i", ""","number":$i""") }.joinToString(",")
        val fifty2 = (51..100).map { i -> account("a$i", ""","number":$i""") }.joinToString(",")
        val maxAccountsJson = v2(
            walletJson("1", "One", fifty1) + "," + walletJson("2", "Two", fifty2),
            "1",
            "100",
        )
        sealedFile.writeBytes(AccountProtection(keys).seal(maxAccountsJson.toByteArray()))
        val book = store.read()
        assertEquals(MAX_ACCOUNTS, book.allAccounts.size)
        assertThrows(WalletException::class.java) {
            store.change { current ->
                current.replaceWallet("2") { it.copy(accounts = it.accounts + Account("a101", "Extra", Network.MONERO)) }
            }
        }
        assertEquals(MAX_ACCOUNTS, store.read().allAccounts.size)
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
