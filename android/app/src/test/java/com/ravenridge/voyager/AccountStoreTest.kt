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

/** The number of an account. It is all that tells two apart if they have the same name and no address. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AccountStoreTest {
    private lateinit var file: File
    private val store get() = AccountStore(file)
    private fun account(id: String, number: String = "") = """{"id":"$id","name":"Main","network":"monero"$number}"""
    private fun numbers() = store.read().map { it.id to it.number }

    @Before
    fun begin() {
        file = File(RuntimeEnvironment.getApplication().noBackupFilesDir.apply { mkdirs() }, "accounts.json")
    }

    @Test
    fun `accounts saved without a number get one once`() {
        file.writeText("""{"version":1,"accounts":[${account("a")},${account("b", ""","number":4""")},${account("c")}]}""")
        val expected = listOf("a" to 5, "b" to 4, "c" to 6)
        assertEquals(expected, numbers())
        assertEquals(6, JSONObject(file.readText()).getInt("last_number"))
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
        } + last("1") + last("\"2\"")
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
