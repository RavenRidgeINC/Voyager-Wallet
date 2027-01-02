package com.ravenridge.voyager

import android.app.Activity
import android.content.ClipboardManager
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Bundle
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
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.performClick
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Before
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

    @Before
    fun resetStorage() {
        TestWalletActivity.sharedKeys.unavailable = false
        TestWalletActivity.sharedKeys.deletionUnavailable = false
        TestWalletActivity.sharedKeys.delete()
        file.delete()
        File(file.parentFile, "accounts.v2").delete()
    }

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
    private fun see(vararg texts: String) = texts.forEach { text -> see(hasText(text) or hasContentDescription(text)) }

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

    private fun savedBook() = JSONObject(activity.keys.savedText(file))
    private fun savedWallets() = savedBook().getJSONArray("wallets").let { all -> List(all.length()) { all.getJSONObject(it) } }
    private fun saved() = savedWallets().first { it.getString("id") == savedBook().getString("active_wallet") }
        .getJSONArray("accounts").let { all -> List(all.length()) { all.getJSONObject(it) } }

    private fun walletJson(id: String, name: String, vararg accounts: JSONObject) =
        JSONObject().put("id", id).put("name", name).put("accounts", JSONArray(accounts.toList()))

    private fun launchBook(activeId: String, vararg wallets: JSONObject, lastNumber: Int = 0, savedState: Bundle? = null) {
        val sealed = File(file.parentFile!!.apply { mkdirs() }, "accounts.v2")
        val text = JSONObject()
            .put("version", 2)
            .put("last_number", lastNumber)
            .put("active_wallet", activeId)
            .put("wallets", JSONArray(wallets.toList()))
            .toString()
        sealed.writeBytes(AccountProtection(TestWalletActivity.sharedKeys).seal(text.toByteArray()))
        activity = Robolectric.buildActivity(TestWalletActivity::class.java).run {
            if (savedState == null) setup() else setup(savedState)
        }.get()
    }

    @Suppress("DEPRECATION")
    private fun walletStateBundle(kept: Bundle): Bundle? =
        kept.getBundle("wallet")?.takeIf { it.containsKey("pages") }
            ?: kept.keySet().firstNotNullOfOrNull { (kept.get(it) as? Bundle)?.let(::walletStateBundle) }

    private fun pickResult(content: JSONObject, request: Intent) {
        screen.waitForIdle()
        Robolectric.setupContentProvider(Files::class.java, "files")
        val uri = Uri.parse("content://files/balance-${System.nanoTime()}.json")
        shadowOf(activity.contentResolver).registerInputStream(uri, content.toString().byteInputStream())
        shadowOf(activity).receiveResult(request, Activity.RESULT_OK, Intent().setData(uri))
    }

    private fun accountNamed(id: String, name: String, network: String, address: String?, balance: JSONObject? = null, number: Int = 0) =
        JSONObject().put("id", id).put("name", name).put("network", network).put("address", address).put("balance", balance)
            .apply { if (number > 0) put("number", number) }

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

    @Test
    fun `create switch rename and remove wallets`() {
        val btcAddress = "1BitcoinEaterAddressDontSendf59kuE"
        launch(account("a1", "bitcoin", btcAddress))

        // Only wallet cannot be removed
        tap("My wallet")
        see("Wallets", "1 account", "New wallet", "Wallet settings")
        tap("Wallet settings")
        see("This is the only wallet, so it can’t be removed.")
        screen.onAllNodes(hasClickAction() and hasText("Remove wallet")).assertCountEquals(0)
        tap("Back")

        // New wallet with empty name becomes "Wallet 2" and opens empty with switcher line
        tap("New wallet")
        tap("Create wallet")
        see("Wallet 2", "Add your first account")

        // New wallet with custom name
        tap("Wallet 2")
        tap("New wallet")
        screen.onAllNodes(hasSetTextAction())[0].performTextInput("Savings")
        tap("Create wallet")
        see("Savings", "Add your first account")

        // Add an account in Savings
        enter(ones)
        tap("Ethereum")
        tap("Add account")
        see("Open Ethereum, Ethereum, 0x1111…1111")
        assertEquals("Savings", savedWallets().first { it.getString("id") == savedBook().getString("active_wallet") }.getString("name"))

        // Switch back to My wallet
        tap("Savings")
        tap("My wallet")
        see("Open Main, Bitcoin, 1Bit…9kuE")
        screen.onAllNodes(hasText("ETH", substring = true)).assertCountEquals(0)

        // Rename Savings -> Vault and remove it
        tap("My wallet")
        tap("Savings")
        see("Open Ethereum, Ethereum, 0x1111…1111")
        tap("Savings")
        tap("Wallet settings")
        tap("Rename wallet")
        screen.onAllNodes(hasSetTextAction())[0].performTextReplacement("Vault")
        tap("Save name")
        screen.waitUntil(20_000) { screen.onAllNodes(hasText("Save name")).fetchSemanticsNodes().isEmpty() }
        see("Vault")
        assertEquals("Vault", savedWallets().first { it.getString("id") == savedBook().getString("active_wallet") }.getString("name"))
        tap("Vault")
        tap("Wallet settings")
        tap("Remove wallet")
        see("Remove Vault?", "This removes the wallet and 1 account from Voyager. Your money stays where it is.")
        tap("Cancel")
        assertEquals(3, savedWallets().size)
        tap("Vault")
        tap("Wallet settings")
        tap("Remove wallet")
        tap("Remove wallet")
        see("My wallet", "Open Main, Bitcoin, 1Bit…9kuE")
        assertEquals(2, savedWallets().size)

        // Forget everything covers all wallets
        tap("Forget everything")
        val dialog = hasAnyAncestor(isDialog())
        see("This deletes every wallet, account, address and balance from this phone. Your money stays where it is.")
        screen.onNode(dialog and hasClickAction() and hasText("Forget everything")).performClick()
        see("My wallet", "Add your first account")
    }

    @Test
    fun `the last open wallet opens when a file can be read again`() {
        val sealed = File(file.parentFile!!.apply { mkdirs() }, "accounts.v2")
        val protection = AccountProtection(TestWalletActivity.sharedKeys)
        sealed.writeBytes(protection.seal("damaged".toByteArray()))
        launch()
        see("Your accounts can’t be read")
        val first = walletJson("00000000-0000-0000-0000-000000000001", "My wallet", account("a1", "ethereum", ones).put("number", 1))
        val second = walletJson("00000000-0000-0000-0000-000000000002", "Savings", account("a2", "base", twos).put("number", 2))
        val book = JSONObject().put("version", 2).put("last_number", 2).put("active_wallet", second.getString("id"))
            .put("wallets", JSONArray(listOf(first, second)))
        sealed.writeBytes(protection.seal(book.toString().toByteArray()))
        tap("Try again")
        see("Savings", "Open Main, Base, 0x2222…2222")
    }

    @Test
    fun `the same address in two wallets names the other wallet`() {
        val w1 = "00000000-0000-0000-0000-000000000001"
        val w2 = "00000000-0000-0000-0000-000000000002"
        val btcAddress = "1BitcoinEaterAddressDontSendf59kuE"
        launchBook(
            w2,
            walletJson(
                w1, "Primary",
                accountNamed("a1", "EthOne", "ethereum", ones, number = 1),
                accountNamed("a2", "ColdBtc", "bitcoin", btcAddress, number = 2),
            ),
            walletJson(w2, "Savings"),
            lastNumber = 2,
        )

        // EVM address shows "Already added in Primary" on Ethereum and is still addable on Base
        enter(ones)
        see("Which network?")
        see(choice and hasText("Already added in Primary") and isNotEnabled())
        tap("Base")
        tap("Add account")
        see("Open Base, Base, 0x1111…1111")

        // Single-network address names both account and wallet
        enter(btcAddress)
        tap("Add account")
        see("You already added this account as ColdBtc in the wallet Primary.")
        assertEquals(1, saved().size)

        // Duplicate in the same wallet keeps the short message without "in ..."
        tap("Back")
        enter(ones)
        see(choice and hasText("Base") and hasText("Already added") and isNotEnabled())
        screen.onAllNodes(choice and hasText("Already added in Savings")).assertCountEquals(0)
    }

    @Test
    fun `nothing of one wallet shows in another`() {
        val w1 = "00000000-0000-0000-0000-000000000001"
        val w2 = "00000000-0000-0000-0000-000000000002"
        val sol1 = "11111111111111111111111111111111"
        launchBook(
            w1,
            walletJson(
                w1, "My wallet",
                accountNamed("a1", "Main", "ethereum", ones, balance("ethereum", 1_700_000_000, "ETH" to "5", "USDC" to "0"), number = 1),
                accountNamed("a2", "Main", "ethereum", twos, balance("ethereum", 1_700_000_000, "ETH" to "2", "USDC" to "0"), number = 2),
                accountNamed("a3", "Coin", "solana", "So11111111111111111111111111111111111111112", balance("solana", 1_700_000_000, "SOL" to "9"), number = 3),
            ),
            walletJson(
                w2, "Travel",
                accountNamed("b1", "Main", "solana", sol1, balance("solana", 1_700_000_000, "SOL" to "1.25"), number = 4),
            ),
            lastNumber = 4,
        )
        // Filter and expand coins in Wallet 1
        tap("All networks")
        tap("Ethereum")
        tap("Coins")
        tap("Ether")
        see("Open Main, Ethereum, 0x1111…1111")

        // Switch to Wallet 2: unfiltered Accounts tab, only SOL, no twin mark from Wallet 1
        tap("My wallet")
        tap("Travel")
        see(hasText("1 of 1 account included", substring = true))
        see("1.25 SOL", "Open Main, Solana, 1111…1111")
        screen.onAllNodes(hasText("ETH", substring = true)).assertCountEquals(0)
        screen.onAllNodes(hasText("0x1111", substring = true)).assertCountEquals(0)
        screen.onAllNodes(hasText("9 SOL", substring = true)).assertCountEquals(0)

        // Receive sheet only shows Wallet 2's account
        tap("Receive")
        see("Show address and QR code for Main, Solana, 1111…1111")
        screen.onAllNodes(hasContentDescription("Ethereum", substring = true)).assertCountEquals(0)
        tap("Close")

        // Balance file sheet only offers Wallet 2's matching account
        tap("Balance file")
        pick(balance("solana", 1_700_000_001, "SOL" to "3"))
        see("Use balance file for Main, Solana, 1111…1111")
        screen.onAllNodes(hasContentDescription("Use balance file for Coin", substring = true)).assertCountEquals(0)
    }

    @Test
    fun `wallet limit of 20 is enforced`() {
        val twenty = (1..MAX_WALLETS).map { i -> walletJson(i.toString(16), "W$i") }.toTypedArray()
        launchBook("1", *twenty, lastNumber = 0)
        tap("W1")
        see("Voyager can hold $MAX_WALLETS wallets. Remove one first.")
        screen.onAllNodes(hasClickAction() and hasText("New wallet")).assertCountEquals(0)
    }

    @Test
    fun `account limit of 100 counts across wallets`() {
        // 100 accounts split 60 + 40 across two wallets
        val w1 = "00000000-0000-0000-0000-000000000001"
        val w2 = "00000000-0000-0000-0000-000000000002"
        val sixty = (1..60).map { i -> accountNamed("a$i", "A$i", "monero", null, number = i) }.toTypedArray()
        val forty = (61..100).map { i -> accountNamed("a$i", "A$i", "monero", null, number = i) }.toTypedArray()
        launchBook(w2, walletJson(w1, "One", *sixty), walletJson(w2, "Two", *forty), lastNumber = 100)
        enter(ones)
        tap("Ethereum")
        tap("Add account")
        see("Voyager can hold $MAX_ACCOUNTS accounts. Remove one first.")
        assertEquals(40, saved().size)
    }

    @Test
    fun `open wallet survives rotation and process death and foreign page is dropped`() {
        val w1 = "00000000-0000-0000-0000-000000000001"
        val w2 = "00000000-0000-0000-0000-000000000002"
        val btcAddress = "1BitcoinEaterAddressDontSendf59kuE"
        val controller = Robolectric.buildActivity(TestWalletActivity::class.java).apply {
            val sealed = File(file.parentFile!!.apply { mkdirs() }, "accounts.v2")
            val text = JSONObject()
                .put("version", 2)
                .put("last_number", 2)
                .put("active_wallet", w2)
                .put("wallets", JSONArray(listOf(
                    walletJson(w1, "First", accountNamed("a1", "Alpha", "ethereum", ones, number = 1)),
                    walletJson(w2, "Second", accountNamed("b1", "Beta", "bitcoin", btcAddress, number = 2)),
                ))).toString()
            sealed.writeBytes(AccountProtection(TestWalletActivity.sharedKeys).seal(text.toByteArray()))
        }
        activity = controller.setup().get()
        see("Second", "Open Beta, Bitcoin, 1Bit…9kuE")
        tap("Open Beta, Bitcoin, 1Bit…9kuE")
        see("Remove account")

        // Process death keeps Wallet 2 and account Beta open
        val savedBundle = Bundle()
        controller.pause().stop().saveInstanceState(savedBundle).destroy()
        val restored = Robolectric.buildActivity(TestWalletActivity::class.java).setup(savedBundle)
        activity = restored.get()
        see("Beta", "Remove account")

        // Restoring Wallet 1 with a page pointing at Wallet 2's account b1 drops that page
        val tampered = Bundle()
        restored.pause().stop().saveInstanceState(tampered).destroy()
        walletStateBundle(tampered)!!.putString("active wallet", w1)
        activity = Robolectric.buildActivity(TestWalletActivity::class.java).setup(tampered).get()
        see("First", "Open Alpha, Ethereum, 0x1111…1111")
        screen.onAllNodes(hasText("Beta", substring = true)).assertCountEquals(0)
    }

    @Test
    fun `a file chosen before switching wallets is not applied to the other wallet`() {
        val w1 = "00000000-0000-0000-0000-000000000001"
        val w2 = "00000000-0000-0000-0000-000000000002"
        val controller = Robolectric.buildActivity(TestWalletActivity::class.java).apply {
            val sealed = File(file.parentFile!!.apply { mkdirs() }, "accounts.v2")
            val text = JSONObject()
                .put("version", 2)
                .put("last_number", 2)
                .put("active_wallet", w1)
                .put("wallets", JSONArray(listOf(
                    walletJson(w1, "First", accountNamed("a1", "One", "bitcoin", null, number = 1)),
                    walletJson(w2, "Second", accountNamed("b1", "Two", "bitcoin", null, number = 2)),
                ))).toString()
            sealed.writeBytes(AccountProtection(TestWalletActivity.sharedKeys).seal(text.toByteArray()))
        }
        activity = controller.setup().get()
        see("First")
        tap("Balance file")
        val request = shadowOf(activity).nextStartedActivityForResult.intent

        // Switch wallets while the file picker is open
        tap("First")
        tap("Second")
        see("Second", "Open Two, Bitcoin, No address, Account 2")

        // Now deliver the file result
        pickResult(balance("bitcoin", 1_700_000_000, "BTC" to "1.5"), request)
        see("The open wallet changed while this file was selected. Open it again for the wallet you want.")
        screen.onAllNodes(hasText("1.5 BTC", substring = true)).assertCountEquals(0)
        assertFalse(savedWallets()[0].getJSONArray("accounts").getJSONObject(0).has("balance"))
        assertFalse(savedWallets()[1].getJSONArray("accounts").getJSONObject(0).has("balance"))
    }
}


class TestWalletActivity : MainActivity() {
    internal val keys = sharedKeys
    internal override fun accountKeys(): AccountKeys = keys

    companion object {
        internal val sharedKeys = TestAccountKeys()
    }
}
