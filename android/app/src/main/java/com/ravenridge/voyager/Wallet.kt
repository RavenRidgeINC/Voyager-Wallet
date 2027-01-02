package com.ravenridge.voyager

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.text.BreakIterator
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale

internal enum class Network(val id: String, val title: String, val coins: List<String>) {
    ETHEREUM("ethereum", "Ethereum", listOf("ETH", "USDC")),
    BASE("base", "Base", listOf("ETH", "USDC")),
    BITCOIN("bitcoin", "Bitcoin", listOf("BTC")),
    SOLANA("solana", "Solana", listOf("SOL")),
    NEAR("near", "NEAR", listOf("NEAR")),
    MONERO("monero", "Monero", listOf("XMR")),
    ARBITRUM("arbitrum", "Arbitrum", listOf("ETH", "USDC")),
    OPTIMISM("optimism", "Optimism", listOf("ETH", "USDC")),
    POLYGON("polygon", "Polygon", listOf("POL", "USDC")),
    ;

    companion object {
        fun of(id: String): Network = entries.firstOrNull { it.id == id } ?: throw JSONException("Unknown network")
    }
}

internal data class Balance(val symbol: String, val amount: String) {
    val coin get() = symbol.substringBefore(' ')

    /** What this amount is, unless it is the balance itself. */
    val part: String?
        get() = when (symbol) {
            "XMR unlocked" -> "ready to spend"
            "NEAR locked" -> "locked"
            else -> null
        }
    val label get() = if (symbol == "XMR total") coin else symbol
    val none get() = amount == "0"
    val name get() = coinName(coin) + part?.let { ", $it" }.orEmpty()
}

internal fun coinName(coin: String) = when (coin) {
    "ETH" -> "Ether"
    "USDC" -> "USD Coin"
    "BTC" -> "Bitcoin"
    "SOL" -> "Solana"
    "XMR" -> "Monero"
    else -> coin
}

internal data class Snapshot(
    val network: Network,
    val observedAt: Long,
    val balances: List<Balance>,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("version", 1)
        .put("chain", network.id)
        .put("observed_at", observedAt)
        .put("balances", JSONArray(balances.map { JSONObject().put("symbol", it.symbol).put("amount", it.amount) }))
}

internal data class Account(
    val id: String,
    val name: String,
    val network: Network,
    val address: String? = null,
    val snapshot: Snapshot? = null,
    /** Tells accounts without an address apart. It is given when the account is saved and never changes. */
    val number: Int = 0,
) {
    /** The balance itself, without the parts it is made of. */
    val coins get() = snapshot?.balances.orEmpty().filter { it.part == null }
}

/** A named group of accounts. It has no keys. */
internal data class Wallet(
    val id: String,
    val name: String,
    val accounts: List<Account> = emptyList(),
)

/** Every wallet, and the one that is open. */
internal data class WalletBook(
    val wallets: List<Wallet>,
    val activeId: String,
) {
    val active: Wallet get() = wallets.firstOrNull { it.id == activeId } ?: wallets.first()
    val allAccounts: List<Account> get() = wallets.flatMap { it.accounts }

    fun replaceWallet(id: String, edit: (Wallet) -> Wallet): WalletBook =
        copy(wallets = wallets.map { if (it.id == id) edit(it) else it })
}

/** An operation error with a message safe to show in the app. */
internal class WalletException(message: String) : Exception(message)

internal const val MAX_WALLETS = 20
internal const val MAX_ACCOUNTS = 100
internal const val MAX_NAME = 24
internal const val DEFAULT_WALLET_NAME = "My wallet"
internal const val FIRST_WALLET_ID = "00000000-0000-0000-0000-000000000001"

/** The start of a text without cutting an emoji or an accented letter in two. */
internal fun String.cut(length: Int): String {
    if (this.length <= length) return this
    val letters = BreakIterator.getCharacterInstance(Locale.ROOT)
    letters.setText(this)
    return take(letters.preceding(length + 1))
}

/** Characters that take room but show nothing. Unicode doesn't count them as spaces. */
private val blanks = setOf(0x034F, 0x115F, 0x1160, 0x17B4, 0x17B5, 0x2800, 0x3164, 0xFFA0)
private val unseen = setOf(
    CharCategory.CONTROL, CharCategory.FORMAT, CharCategory.SURROGATE, CharCategory.LINE_SEPARATOR, CharCategory.PARAGRAPH_SEPARATOR,
)

/** A name without the characters nobody can see. Some of them turn the writing direction around. Those that belong to an emoji stay. */
internal fun legible(name: String): String = buildString {
    val category = { point: Int? -> point?.let { CharCategory.valueOf(Character.getType(it)) } }
    val points = name.codePoints().toArray()
    for ((at, point) in points.withIndex()) {
        val last = if (isEmpty()) null else codePointBefore(length)
        val stays = when (point) {
            0x200D -> (last == 0xFE0F || category(last) in setOf(CharCategory.OTHER_SYMBOL, CharCategory.MODIFIER_SYMBOL)) &&
                category(points.getOrNull(at + 1)) == CharCategory.OTHER_SYMBOL
            in 0xFE00..0xFE0F -> isNotBlank()
            else -> point !in blanks && category(point) !in unseen
        }
        if (stays) appendCodePoint(point)
    }
}

/** A clock may be a little off. A day is more than that, so such a date says nothing about when a balance was read. */
internal val Snapshot.inFuture get() = observedAt > Instant.now().epochSecond + 86_400

/** Whether somebody may lose a newer balance if this one takes the place of the [last]. A date in the future is never the newer one. */
internal fun Snapshot.doubtfulAfter(last: Snapshot) = !last.inFuture && (inFuture || observedAt < last.observedAt)

/** What a balance file says about its time, after a [word] such as "Reported". */
internal fun Snapshot.dated(word: String) =
    "$word ${minute(observedAt)}. This file isn’t verified." + if (inFuture) " This file’s date is in the future." else ""

internal fun parseSnapshot(payload: String): Snapshot {
    val document = JSONObject(payload)
    if (document.getInt("version") != 1) throw JSONException("Unknown snapshot version")
    val items = document.getJSONArray("balances")
    val balances = List(items.length()) { index ->
        val entry = items.getJSONObject(index)
        Balance(entry.getString("symbol"), entry.getString("amount"))
    }
    return Snapshot(Network.of(document.getString("chain")), document.getLong("observed_at"), balances)
}

/** For balances from outside: a file somebody chose, the saved accounts, and what Android kept while the app was closed. */
internal fun checkedSnapshot(payload: String): Snapshot {
    if (!NativeWallet.validateSnapshot(payload)) throw JSONException("Invalid balance")
    return parseSnapshot(payload)
}

/** Six made-up accounts, or nothing if the native library is broken. */
internal fun loadSampleAccounts(): List<Account>? = try {
    val items = JSONArray(NativeWallet.sampleAccounts())
    List(items.length()) { index ->
        val entry = items.getJSONObject(index)
        val network = Network.of(entry.getString("chain"))
        val snapshot = parseSnapshot(NativeWallet.demo(network.id))
        if (snapshot.network != network || snapshot.observedAt != 0L) throw JSONException("Wrong sample balance")
        Account(entry.getString("id"), entry.getString("name"), network, entry.getString("address").ifEmpty { null }, snapshot, index + 1)
    }.takeIf { it.isNotEmpty() }
} catch (_: LinkageError) {
    null
} catch (_: JSONException) {
    null
}

/** What pasted text is. The checks are in Rust. */
internal class Inspection(val secret: Boolean, val networks: List<Network>)

internal fun inspect(text: String): Inspection {
    val result = JSONObject(NativeWallet.inspectAddress(text))
    val chains = result.getJSONArray("chains")
    return Inspection(
        secret = result.getBoolean("secret"),
        networks = List(chains.length()) { Network.of(chains.getString(it)) },
    )
}

internal fun sameAddress(network: Network, first: String, second: String) =
    NativeWallet.compareAddresses(network.id, first, second) == 1

/** What tells an account apart from the others in its wallet: every row, question and name for a screen reader takes it from here. */
internal class Identity(account: Account, val preview: String?, /** Whether another one has this name on this network. */ val twin: Boolean) {
    val name = account.name
    val network = account.network.title
    private val marks = listOfNotNull(preview).ifEmpty { listOf("No address", "Account ${account.number}") }
    val mark = marks.joinToString(" · ")
    val spoken = (listOf(name, network) + marks).joinToString()
}

/** By the ID of the account. This needs the whole wallet, because an address is only shortened as far as it still differs from the others. */
internal fun identities(accounts: List<Account>): Map<String, Identity> {
    val addresses = accounts.mapNotNull { it.address }
    val short = NativeWallet.previews(addresses.joinToString(" ")).split(' ')
    // Rather a whole address than one in the wrong place.
    val previews = if (short.size == addresses.size) addresses.zip(short).toMap() else emptyMap()
    return accounts.associate { account ->
        val twin = accounts.any { it.id != account.id && it.network == account.network && it.name.equals(account.name, ignoreCase = true) }
        account.id to Identity(account, account.address?.let { previews[it]?.ifEmpty { null } ?: it }, twin)
    }
}

/** How much of a coin one account has. */
internal class Holding(val account: Account, val balance: Balance)

/** One coin and the accounts that have some of it, or all that could if nobody has any. */
internal class CoinTotal(val total: Balance, val holdings: List<Holding>)

/** What accounts add up to. An account without a balance is not [included], and never counted as zero. */
internal class Overview(val coins: List<CoinTotal>, val included: Int, val oldest: Long?)

/** The order on the page. "XMR unlocked" is already part of the total. */
private val coinOrder = listOf("ETH", "USDC", "BTC", "SOL", "NEAR", "NEAR locked", "XMR total", "POL")

/** The web app has the same rule in crates/web/src/holdings.rs. */
internal fun overview(accounts: List<Account>): Overview {
    val all = coinOrder.mapNotNull { symbol ->
        val holdings = accounts.flatMap { account ->
            account.snapshot?.balances.orEmpty().filter { it.symbol == symbol }.map { Holding(account, it) }
        }
        if (holdings.isEmpty()) return@mapNotNull null
        val total = Balance(symbol, NativeWallet.sum(holdings.joinToString(" ") { it.balance.amount }))
        CoinTotal(total, if (total.none) holdings else holdings.filterNot { it.balance.none })
    }
    // A coin nobody has only matters if there is nothing else to show.
    val coins = all.filterNot { it.total.none }.ifEmpty { all }
    val read = accounts.mapNotNull { it.snapshot }
    return Overview(coins, read.size, read.filterNot { it.inFuture }.minOfOrNull { it.observedAt })
}

internal fun List<Account>.on(network: Network?) = if (network == null) this else filter { it.network == network }
internal val List<Account>.networks get() = map { it.network }.distinct().sorted()

/** The name for an account without one: the network, numbered if that is taken. */
internal fun freeName(network: Network, accounts: List<Account>): String =
    generateSequence(1) { it + 1 }
        .map { if (it == 1) network.title else "${network.title} $it" }
        .first { name -> accounts.none { it.name == name } }

/** The name for a wallet without one: "Wallet 2", "Wallet 3" and so on. */
internal fun freeWalletName(wallets: List<Wallet>): String =
    generateSequence(2) { it + 1 }
        .map { "Wallet $it" }
        .first { name -> wallets.none { it.name.equals(name, ignoreCase = true) } }

internal fun accountCount(count: Int): String = if (count == 1) "1 account" else "$count accounts"

internal class Quote(val amount: String, val remaining: String, val fee: String, val feeCoin: String)

/** A fee calculation on sample balances. Throws with the reason when the amount does not work. */
internal fun quote(network: Network, coin: String, amount: String): Quote {
    val result = JSONObject(NativeWallet.preview(network.id, coin, amount))
    if (result.has("error")) throw WalletException(result.getString("error"))
    return Quote(result.getString("amount"), result.getString("remaining"), result.getString("fee"), result.getString("fee_symbol"))
}

/** Why this sample account can't pay a fee, whatever the amount. */
internal fun feeProblem(network: Network, coin: String): String? = try {
    quote(network, coin, NativeWallet.most(network.id, coin))
    null
} catch (problem: WalletException) {
    problem.message
}

/** Sample value in cents. The parts of a balance are not counted twice. */
internal fun sampleCents(balances: List<Balance>): Long =
    balances.filter { it.part == null }.sumOf { NativeWallet.sampleCents(it.coin, it.amount).coerceAtLeast(0) }

internal fun dollars(cents: Long): String =
    "$" + NativeWallet.grouped((cents / 100).toString()) + "." + (cents % 100).toString().padStart(2, '0')

// A file can claim any time, so its date is always shown as it is.
private val day = DateTimeFormatter.ofPattern("d MMM uuuu", Locale.US).withZone(ZoneOffset.UTC)
private val minute = DateTimeFormatter.ofPattern("d MMM uuuu 'at' HH:mm 'UTC'", Locale.US).withZone(ZoneOffset.UTC)

internal fun day(seconds: Long): String = day.format(Instant.ofEpochSecond(seconds))
internal fun minute(seconds: Long): String = minute.format(Instant.ofEpochSecond(seconds))
