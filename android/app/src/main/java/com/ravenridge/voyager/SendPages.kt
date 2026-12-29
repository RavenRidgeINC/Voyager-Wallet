package com.ravenridge.voyager

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

internal const val COIN = "coin"
private const val TO = "to"
private const val AMOUNT = "amount"

/** The address somebody confirmed although it looks like another one. Any other address has to be confirmed again. */
private const val SURE = "sure"

/** Opens the fee calculator. It starts with the coin somebody is most likely to send. */
internal fun send(model: WalletModel, from: Account) = model.open(Screen.SEND, ID to from.id, COIN to usualCoin(from))
private fun usualCoin(from: Account) = if (from.network == Network.BASE) "USDC" else from.network.coins.first()

/** A new account never inherits the old address or amount. */
internal fun sendFrom(model: WalletModel, page: Page, from: Account) {
    model.close()
    page.clear()
    page[ID] = from.id
    page[COIN] = usualCoin(from)
}

/** A new coin never inherits the old amount. */
internal fun sendCoin(model: WalletModel, page: Page, coin: String) {
    model.close()
    if (coin != page[COIN]) page.forget(AMOUNT)
    page[COIN] = coin
}

@Composable
private fun ColumnScope.SendHead(model: WalletModel, page: Page) {
    BackLink("Back", model::back)
    Title(page.screen.title)
    Quiet(Screen.SAMPLE.title)
}

@Composable
internal fun Send(model: WalletModel, page: Page, from: Account) = PageFrame(page, page.screen.title, lead = { SendHead(model, page) }) {
    val network = from.network
    val coin = page[COIN]
    val to = remember(from, page[TO]) { recipient(from, page[TO]) }
    val quote = remember(from, coin, page[AMOUNT]) { runCatching { quote(network, coin, page[AMOUNT]) } }
    val short = remember(from, coin) { feeProblem(network, coin) }
    val recipient = (to as? Recipient.Usable)?.takeIf { it.twin == null || it.address == page[SURE] }

    Heading("From")
    Picker("${from.name} · ${network.title}", { Planet(network, 30.dp) }) { model.show(Sheet.FROM) }
    To(page, network, to)
    AmountField(model, page, coin, quote, short)
    Sides(
        start = { Quiet("${from.coins.first { it.coin == coin }.shown().text} available", Type.note) },
        end = { Link("Send all", { page.enter(AMOUNT, NativeWallet.most(network.id, coin)) }, style = Type.noteStrong) },
    )
    Entry("Sample fee") { Value(shown(NativeWallet.fee(network.id, coin), network.coins.first()).text) }
    Entry("Left in ${from.name}") { Value(quote.getOrNull()?.let { shown(it.remaining, coin).text } ?: "—") }
    if (short != null) Note(short, warn = true)
    ActionButton(
        "Review",
        {
            for (field in listOf(TO, AMOUNT, SURE)) page.setTried(field)
            if (to !is Recipient.Usable) page.focus(TO) else if (quote.isFailure) page.focus(AMOUNT)
            if (recipient != null && quote.isSuccess) {
                model.open(Screen.REVIEW, ID to from.id, COIN to coin, AMOUNT to page[AMOUNT], TO to recipient.address)
            }
        },
        Modifier.padding(top = 14.dp), dimmed = recipient == null || quote.isFailure,
    )
}

@Composable
private fun Value(text: String) = Text(text, style = Type.amountMedium)

@Composable
private fun To(page: Page, network: Network, to: Recipient) = Column(Modifier.padding(top = 16.dp)) {
    val problem = when (to) {
        is Recipient.Missing -> "Enter a public address."
        is Recipient.Wrong -> to.problem
        else -> null
    }.takeIf { page.tried(TO) }
    PageField(page, TO, "To", Input.ADDRESS, problem, placeholder = "Public address", onChange = { page.setTried(SURE, false) })
    HelperBox {
        Text("Fill in an address for you", Modifier.padding(top = 10.dp), style = Type.note)
        Sides(
            start = { Link("Example", { page.enter(TO, samplePayee(network)) }, style = Type.noteStrong) },
            end = { Link("Lookalike", { page.enter(TO, fakePayee(network)) }, style = Type.noteStrong) },
        )
    }
    // Scammers make addresses that start and end like one you know, so a glance won't catch them.
    if (to is Recipient.Usable && to.twin != null) WarningBox {
        val warn = LocalPalette.current.warn
        Column(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            Text("This address looks like another one", style = Type.strong, color = warn)
            Text("Someone may have copied the ends. Check the middle.", style = Type.note)
        }
        Quiet(to.whose, Type.note, Modifier.padding(top = 8.dp))
        Address(to.twin, unlike = to.address)
        Quiet("Address entered", Type.note, Modifier.padding(top = 8.dp))
        Address(to.address, unlike = to.twin)
        val sure = page[SURE] == to.address
        Tick(sure, { page[SURE] = if (it) to.address else "" }, "I checked the full address")
        if (!sure && page.tried(SURE)) Note("Confirm the address to continue.", warn = true)
    }
}

@Composable
private fun AmountField(model: WalletModel, page: Page, coin: String, quote: Result<Quote>, short: String?) {
    val typed = page[AMOUNT]
    // "0." is on its way to being an amount.
    val unfinished = typed.trim().trim('0', '.', ',').isEmpty() || typed.trimEnd().last() in ".,"
    val problem = when {
        quote.isSuccess -> null
        typed.isEmpty() -> "Enter an amount.".takeIf { page.tried(AMOUNT) }
        page.tried(AMOUNT) || !unfinished -> quote.exceptionOrNull()?.message
        else -> null
    }
    Column(Modifier.padding(top = 16.dp)) {
        PageField(
            page, AMOUNT, "Amount", Input.AMOUNT, problem.takeIf { it != short }, placeholder = "0", last = true,
            side = {
                val spoken = "$coin, choose another coin"
                Link(coin, { model.show(Sheet.COIN) }, Modifier.padding(horizontal = 12.dp), after = Icons.down, spoken = spoken)
            },
        )
    }
}

@Composable
internal fun Review(model: WalletModel, page: Page, from: Account) = PageFrame(page, page.screen.title, lead = { SendHead(model, page) }) {
    val coin = page[COIN]
    val quote = remember(page) { runCatching { quote(from.network, coin, page[AMOUNT]) }.getOrNull() }
    if (quote == null) {
        Note("This amount no longer works. Go back and change it.", warn = true)
        return@PageFrame
    }
    Entry("From") { Value("${from.name} · ${from.network.title}") }
    Entry("Amount") { Value(shown(quote.amount, coin).text) }
    Entry("Fee") { Value(shown(quote.fee, quote.feeCoin).text) }
    Entry("Left") { Value(shown(quote.remaining, coin).text) }
    Heading("To", Modifier.padding(top = 14.dp))
    Address(page[TO], Modifier.padding(top = 4.dp))
    Note("Voyager can’t send yet. Nothing left the sample wallet.")
    ActionButton("Done", { model.sent() }, Modifier.padding(top = 14.dp))
}
