package com.ravenridge.voyager

import android.app.Activity
import android.content.ClipboardManager
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.isNotEnabled
import androidx.compose.ui.test.isSelected
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.performClick
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** The app as somebody uses it, on the JVM with the real Rust library. All accounts are made up. docs/android.md says how to run this. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], qualifiers = "w360dp-h1000dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class WalletAppTest {
    @get:Rule(order = 0)
    val offline = Offline()

    @get:Rule(order = 1)
    val screen = createEmptyComposeRule()

    private lateinit var activity: TestWalletActivity
    private val file get() = File(RuntimeEnvironment.getApplication().noBackupFilesDir, "accounts.json")
    private val ones = "0x" + "1".repeat(40)
    private val twos = "0x" + "2".repeat(40)
    private val evm = listOf("Ethereum", "Base", "Arbitrum", "Optimism", "Polygon")
    private val choice = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)

    private fun balance(network: String, at: Long, vararg amounts: Pair<String, String>) = JSONObject()
        .put("version", 1).put("chain", network).put("observed_at", at)
        .put("balances", JSONArray(amounts.map { (symbol, amount) -> JSONObject().put("symbol", symbol).put("amount", amount) }))

    private fun account(id: String, network: String, address: String?, balance: JSONObject? = null) =
        JSONObject().put("id", id).put("name", "Main").put("network", network).put("address", address).put("balance", balance)

    private fun launch(vararg accounts: JSONObject) {
        if (accounts.isNotEmpty()) {
            file.parentFile!!.mkdirs()
            file.writeText(JSONObject().put("version", 1).put("accounts", JSONArray(accounts.toList())).toString())
        }
        activity = Robolectric.buildActivity(TestWalletActivity::class.java).setup().get()
    }

    @Test
    fun protectWalletWindowAndReviewBothBalances() {
        launch()
        val flag = android.view.WindowManager.LayoutParams.FLAG_SECURE
        assertEquals(flag, activity.window.attributes.flags and flag)
        val to = samplePayee(Network.ETHEREUM)
        val report = JSONObject(NativeWallet.review("ethereum", "main", to, "USDC", "10.25"))
        assertEquals(to, report.getString("recipient"))
        assertEquals("1.24374", report.getJSONArray("changes").getJSONObject(1).getString("after"))
        assertEquals("", NativeWallet.review("base", "main", to, "ETH", "0.00001"))
    }

    @Test
    fun reviewSampleTransferOnScreen() {
        launch()
        tap("Try the sample wallet")
        tap("Send")
        tap("Example")
        screen.onAllNodes(hasSetTextAction())[1].performTextInput("0.1")
        tap("Review")
        see("Balance changes")
        see("1.245 → 1.14458")
        see("Offline example only. Fixed fee. No execution, signing or sending.")
        tap("Done")
        see("Sample wallet")
    }

    @Test
    fun exampleRecipientsPassTheSameChecksAsTypedOnes() {
        for (account in loadSampleAccounts()!!.filter { it.address != null }) {
            val network = account.network
            val lookalike = fakePayee(network)
            val payee = recipient(account, lookalike) as Recipient.Usable
            assertEquals(samplePayee(network), payee.twin)
            val asset = network.coins.first()
            val report = JSONObject(NativeWallet.review(network.id, account.id, payee.address, asset, "0.00001"))
            assertEquals(lookalike, report.getString("recipient"))
        }
    }

    private fun see(what: SemanticsMatcher) = screen.waitUntil(what.description, 20_000) { screen.onAllNodes(what).fetchSemanticsNodes().isNotEmpty() }
    private fun see(text: String) = see(hasText(text) or hasContentDescription(text))

    /** Fails if two things have this name. */
    private fun tap(name: String) {
        val control = hasClickAction() and (hasText(name) or hasContentDescription(name))
        see(control)
        screen.onNode(control).performClick()
    }

    /** Opens the page for a new account and fills in an address. */
    private fun enter(address: String) {
        tap("Add account")
        see("Public address")
        screen.onAllNodes(hasSetTextAction())[0].performTextInput(address)
    }

    /** Answers the system's file picker. */
    private fun pick(content: JSONObject) {
        screen.waitForIdle()
        val request = shadowOf(activity).nextStartedActivityForResult.intent
        Robolectric.setupContentProvider(Files::class.java, "files")
        val uri = Uri.parse("content://files/balance.json")
        shadowOf(activity.contentResolver).registerInputStream(uri, content.toString().byteInputStream())
        shadowOf(activity).receiveResult(request, Activity.RESULT_OK, Intent().setData(uri))
    }

    /** The app asks for the type of a file before it reads it. */
    class Files : ContentProvider() {
        override fun onCreate() = true
        override fun getType(uri: Uri) = "application/json"
        override fun query(uri: Uri, columns: Array<String>?, where: String?, values: Array<String>?, order: String?) = null
        override fun insert(uri: Uri, values: ContentValues?) = null
        override fun update(uri: Uri, values: ContentValues?, where: String?, args: Array<String>?) = 0
        override fun delete(uri: Uri, where: String?, args: Array<String>?) = 0
    }

    private fun saved() = JSONObject(activity.keys.savedText(file)).getJSONArray("accounts").let { all -> List(all.length()) { all.getJSONObject(it) } }

    @Test
    fun `the app opens`() {
        launch()
        see("Add your first account")
        see("Add account")
    }

    @Test
    fun forgetReportsKeyCleanupFailureAndCanRetry() {
        launch(account("a1", "ethereum", ones))
        activity.keys.deletionUnavailable = true
        tap("Forget everything")
        val dialog = hasAnyAncestor(isDialog())
        val confirm = dialog and hasClickAction() and hasText("Forget everything")
        see(confirm)
        screen.onNode(confirm).performClick()
        see("Saved accounts deleted")
        assertFalse(file.exists())
        assertFalse(File(file.parentFile, "accounts.v2").exists())
        assertNotNull(activity.keys.existing())

        activity.keys.deletionUnavailable = false
        screen.onNode(dialog and hasContentDescription("Close")).performClick()
        see(confirm)
        screen.onNode(confirm).performClick()
        see("Add your first account")
        assertNull(activity.keys.existing())
    }

    @Test
    fun `two accounts of one name each lead to their own address`() {
        launch(account("a1", "ethereum", ones), account("a2", "ethereum", twos))
        tap("Receive")
        for ((address, preview) in listOf(ones to "0x1111…1111", twos to "0x2222…2222")) {
            tap("Show address and QR code for Main, Ethereum, $preview")
            see("Receive on Ethereum")
            see(address.chunked(6).joinToString(" "))
            tap("Copy address for Main, Ethereum, $preview")
            screen.waitForIdle()
            val clipboard = activity.getSystemService(ClipboardManager::class.java)
            assertEquals(address, clipboard.primaryClip!!.getItemAt(0).text)
            tap("Back")
        }
    }

    @Test
    fun `a balance file goes to the chosen account only`() {
        val before = balance("ethereum", 1_700_000_000, "ETH" to "5", "USDC" to "0")
        launch(account("a1", "ethereum", ones, before), account("a2", "ethereum", twos, before))
        tap("Balance file")
        pick(balance("ethereum", 1_700_000_001, "ETH" to "1.5", "USDC" to "0"))
        tap("Use balance file for Main, Ethereum, 0x2222…2222")
        see("Remove account")
        val (first, second) = saved().map { it.getJSONObject("balance") }
        assertEquals("$before", "$first")
        assertEquals("1.5", second.getJSONArray("balances").getJSONObject(0).getString("amount"))
    }

    @Test
    fun `accounts without an address have a number`() {
        launch(account("a1", "bitcoin", null), account("a2", "bitcoin", null))
        tap("Balance file")
        pick(balance("bitcoin", 1_700_000_000, "BTC" to "0.5"))
        tap("Use balance file for Main, Bitcoin, No address, Account 1")
        see("No address · Account 1")
        assertEquals(listOf(true, false), saved().map { it.has("balance") })
    }

    @Test
    fun `an account with nothing of a coin is not one of its holders`() {
        launch(
            account("a1", "ethereum", ones, balance("ethereum", 1_700_000_000, "ETH" to "1", "USDC" to "7")),
            account("a2", "ethereum", twos, balance("ethereum", 1_700_000_000, "ETH" to "2", "USDC" to "0")),
        )
        tap("Coins")
        see(hasText("Ether") and hasText("2 accounts") and hasText("3 ETH"))
        see(hasText("USD Coin") and hasText("1 account") and hasText("7 USDC"))
        tap("USD Coin")
        see("Open Main, Ethereum, 0x1111…1111")
        screen.onAllNodes(hasContentDescription("Open Main", substring = true)).assertCountEquals(1)
    }

    @Test
    fun `one address is an account of its own on each of five networks`() {
        launch()
        for (network in evm) {
            enter(ones)
            see("Which network?")
            screen.onAllNodes(choice).assertCountEquals(5)
            tap(network)
            tap("Add account")
            see("Open $network, $network, 0x1111…1111")
        }
        assertEquals(evm.reversed().map { it.lowercase() to ones }, saved().map { it.getString("network") to it.getString("address") })
        for (network in evm) {
            tap("Open $network, $network, 0x1111…1111")
            tap("Receive")
            see("Receive on $network")
            see("Only send ${if (network == "Polygon") "POL" else "ETH"} or USDC on $network to this address. Anything else could be lost.")
            tap("Close")
            tap("Back")
        }
    }

    @Test
    fun `an address cannot be added twice on one network`() {
        launch(*(evm - "Arbitrum").mapIndexed { index, it -> account("a$index", it.lowercase(), ones) }.toTypedArray())
        enter(ones)
        see("Which network?")
        val added = choice and hasText("Already added") and isNotEnabled()
        screen.onAllNodes(added).assertCountEquals(4)
        screen.onNode(added and hasText("Polygon")).performClick()
        // Nothing is chosen for somebody, even if only one network is left.
        tap("Add account")
        see("Choose a network to continue.")
        screen.onAllNodes(choice and isSelected()).assertCountEquals(0)
        tap("Arbitrum")
        see(choice and isSelected() and hasText("Arbitrum"))
        tap("Add account")
        see("Open Arbitrum, Arbitrum, 0x1111…1111")
        enter(ones)
        see("You already added this address on Ethereum, Base, Arbitrum, Optimism and Polygon.")
        screen.onAllNodes(choice).assertCountEquals(0)
        tap("Add account")
        screen.waitForIdle()
        assertEquals(5, saved().size)
    }

    @Test
    fun `the Tab key leaves the address field`() {
        launch()
        enter(ones)
        val address = hasSetTextAction() and hasText(ones)
        see(address and isFocused())
        screen.onNode(address).performKeyInput { pressKey(Key.Tab) }
        see(address and isFocused().not())
    }

    @Test
    fun `POL adds up exactly`() {
        launch(
            account("a1", "polygon", ones, balance("polygon", 1_700_000_000, "POL" to "9007199254740993.000000000000000001", "USDC" to "0")),
            account("a2", "polygon", twos, balance("polygon", 1_700_000_000, "POL" to "0.000000000000000002", "USDC" to "0")),
            account("a3", "base", ones, balance("base", 1_700_000_000, "ETH" to "5", "USDC" to "0")),
        )
        tap("Coins")
        see(hasText("POL") and hasText("2 accounts") and hasText("9,007,199,254,740,993.000000000000000003 POL"))
    }
}


class TestWalletActivity : MainActivity() {
    internal val keys = TestAccountKeys()
    internal override fun accountKeys(): AccountKeys = keys
}
