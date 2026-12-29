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
) {
    /** The balance itself, without the parts it is made of. */
    val coins get() = snapshot?.balances.orEmpty().filter { it.part == null }
}

/** A message for the person using the app. Nothing was changed. */
internal class WalletException(message: String) : Exception(message)

internal const val MAX_ACCOUNTS = 100
internal const val MAX_NAME = 24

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
        Account(entry.getString("id"), entry.getString("name"), network, entry.getString("address").ifEmpty { null }, snapshot)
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

/** How much of a coin one account has. */
internal class Holding(val account: Account, val balance: Balance)

/** One coin across the accounts that have a balance of it. */
internal class CoinTotal(val total: Balance, val holdings: List<Holding>)

/** What accounts add up to, in the order of the networks. An account without a balance is not [included], and never counted as zero. */
internal class Overview(val coins: List<CoinTotal>, val included: Int, val oldest: Long?)

internal fun overview(accounts: List<Account>): Overview {
    val coins = accounts.flatMap { account -> account.snapshot?.balances.orEmpty().map { Holding(account, it) } }
        .filter { it.balance.symbol != "XMR unlocked" } // already part of the total
        .sortedWith(compareBy({ it.balance.part != null }, { it.account.network }))
        .groupBy { it.balance.symbol }
        .map { (symbol, holdings) ->
            val sum = NativeWallet.sum(holdings.joinToString(" ") { it.balance.amount })
            CoinTotal(Balance(symbol, sum), holdings)
        }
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
