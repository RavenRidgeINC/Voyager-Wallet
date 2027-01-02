package com.ravenridge.voyager

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

internal const val NO_BALANCE = "No balance yet"
internal const val NEVER_ASKS = "Voyager never asks for a recovery phrase or private key."

/** How the list is shown, and the network it is limited to. */
private const val VIEW = "view"
internal const val ONLY = "only"
private const val ACCOUNTS = "Accounts"
private const val COINS = "Coins"

/** My accounts, and the sample wallet with the same parts. */
@Composable
internal fun Home(model: WalletModel, page: Page, openFile: (String) -> Unit) {
    val accounts = model.accounts(page)
    when {
        page.screen == Screen.HOME && model.unreadable -> Unreadable(model, page)
        accounts.isEmpty() -> FirstAccount(model, page, openFile)
        else -> PageFrame(page, page.screen.title, sky = true, top = 0.dp, lead = { Totals(model, page, accounts, openFile) }) {
            AccountList(model, page, accounts, openFile)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.Totals(model: WalletModel, page: Page, accounts: List<Account>, openFile: (String) -> Unit) {
    val sample = page.screen.sample
    val overview = remember(accounts) { overview(accounts) }
    // The large planet leaves past these.
    val words = { name: String -> Modifier.onBand(page) { page.words[name] = it } }
    if (sample) BackLink(Screen.HOME.title, model::back)
    Row(Modifier.heightIn(min = 28.dp), Arrangement.spacedBy(3.dp), Alignment.CenterVertically) {
        if (sample) {
            Quiet(page.screen.title, Type.note)
        } else {
            val walletName = model.activeWallet?.name ?: DEFAULT_WALLET_NAME
            WalletSwitch(model, "$walletName, totals by coin", Modifier.weight(1f, fill = false), words("wallet"))
        }
        Eye(model, page, LocalPalette.current.ink, tight = true)
    }
    if (sample) {
        BigAmounts(listOf(worth(accounts.flatMap { it.coins })), model.hidden(page), Type.dollars, words = words("totals"))
    } else if (overview.included == 0) {
        Title(NO_BALANCE, Modifier.padding(top = 3.dp).then(words("totals")))
    } else {
        // The first line starts beside the lowest part of the large planet.
        val totals = overview.coins.map { it.total.shown() }
        BigAmounts(totals, model.hidden(page), Type.totals, Modifier.padding(top = 3.dp, end = 56.dp), words("totals"))
    }
    val included = "${overview.included} of ${accounts.size} ${if (accounts.size == 1) "account" else "accounts"} included"
    val facts = if (sample) "Made-up money at sample prices" else included + overview.oldest?.let { " · Oldest ${day(it)}" }.orEmpty()
    Quiet(facts, Type.tiny, Modifier.padding(top = if (sample) 4.dp else 6.dp).then(words("facts")))
    val receive = accounts.any { it.address != null }
    FlowRow(
        Modifier.padding(top = 18.dp).offset(x = if (largeText) 0.dp else (-13).dp),
        Arrangement.spacedBy(14.dp), Arrangement.spacedBy(12.dp),
    ) {
        if (sample) RoundAction("Send", Icons.send, main = true) {
            if (model.hidden(page)) model.show(Sheet.REVEAL) else send(model, accounts.first())
        }
        if (receive) RoundAction("Receive", Icons.receive, main = !sample) { model.show(Sheet.RECEIVE) }
        if (!sample) {
            RoundAction("Add account", Icons.add, main = !receive) { model.open(Screen.ADD) }
            RoundAction("Balance file", Icons.file, main = false, enabled = !model.opening) { openFile("") }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AccountList(model: WalletModel, page: Page, accounts: List<Account>, openFile: (String) -> Unit) {
    // Of a network whose last account is gone, everything is shown again.
    val only = accounts.networks.firstOrNull { it.id == page[ONLY] }
    val listed = remember(accounts, only) { accounts.on(only) }
    val coins = page[VIEW] == COINS
    Sides(
        Modifier.heightIn(min = 60.dp), gap = 4.dp,
        start = { Tabs(model.motion, ACCOUNTS to COINS, if (coins) COINS else ACCOUNTS) { page[VIEW] = it } },
        end = { Link(only?.title ?: ALL_NETWORKS, { model.show(Sheet.FILTER) }, style = Type.noteStrong, after = Icons.down) },
    )
    // What is laid out is already as it will be. What comes after a part that opens or closes is drawn on its way there.
    val changed = model.recent?.takeIf { !page.screen.sample && (it.kind == Change.Kind.ADDED || it.kind == Change.Kind.REMOVED) }
    val totals = remember(listed) { overview(listed).coins }
    val folds = remember(totals) { totals.map { Fold(model.motion, page[opened(it)].isNotEmpty()) } }
    val rest = { row: Int -> if (coins) folds.take(row).sumOf { it.rest.toDouble() }.toFloat() else changed?.rest(row) ?: 0f }
    if (coins) {
        if (totals.isEmpty()) Note("No balances yet.")
        for ((index, coin) in totals.withIndex()) CoinRow(model, page, coin, folds[index], index == 0, Modifier.shifted { rest(index) })
    } else {
        for ((index, account) in listed.withIndex()) {
            if (changed?.kind == Change.Kind.REMOVED && changed.row == index) RemovedRow(changed, first = index == 0)
            val new = changed?.takeIf { it.kind == Change.Kind.ADDED && it.account.id == account.id }
            val moved = if (new == null) Modifier.shifted { rest(index) } else Modifier.uncovered(new, LocalPalette.current.mark)
            AccountRow(model, page, account, index == 0, moved, openFile)
        }
        if (changed?.kind == Change.Kind.REMOVED && changed.row == listed.size) RemovedRow(changed, first = false)
    }
    if (!page.screen.sample) {
        val gap = if (coins && listed.none { it.snapshot != null }) 10.dp else 0.dp
        FlowRow(
            Modifier.shifted { rest(if (coins) folds.size else listed.size) }
                .padding(top = gap).fillMaxWidth().lineAbove().padding(top = 14.dp),
            Arrangement.spacedBy(24.dp, Alignment.CenterHorizontally),
        ) {
            Link(TRY_SAMPLE, { model.open(Screen.SAMPLE) }, style = Type.noteMedium)
            Link("Forget everything", { model.show(Sheet.FORGET) }, style = Type.noteMedium, warn = true)
        }
    }
}

/** How far a row still is from its place, in pixels. */
private fun Change.rest(row: Int) = when {
    kind == Change.Kind.ADDED && row > this.row -> -height * (1 - Timing.both.transform(part(0, Timing.GAP)))
    kind == Change.Kind.REMOVED && row >= this.row -> height * (1 - Timing.both.transform(part(Timing.ROW_LEAVES, Timing.GAP)))
    else -> 0f
}

/** How far the ground of a row goes on beyond its sides. */
private val beyond = 10.dp

/** Covers a row above [top] and below [bottom], but not its ground beside it. */
private fun DrawScope.uncover(top: Float, bottom: Float, row: DrawScope.() -> Unit) =
    clipRect(-beyond.toPx(), top, size.width + beyond.toPx(), bottom, block = row)

/** A new row is uncovered from above while the next ones make room, and stays marked for a while. */
private fun Modifier.uncovered(change: Change, mark: Color) = onSizeChanged { change.height = it.height.toFloat() }.drawWithContent {
    val left = 1 - Timing.both.transform(change.part(0, Timing.GAP))
    val top = Timing.nudge.toPx() * left
    val bottom = size.height - (size.height - Timing.nudge.toPx()) * left
    translate(top = -top) {
        rowGround(mark, beyond, top, bottom, alpha = 1 - change.part(0, Timing.MARK))
        uncover(top, bottom) { this@drawWithContent.drawContent() }
    }
}

/** What is left of a removed account: its planet and name, for as long as they leave. It takes no room. */
@Composable
private fun RemovedRow(change: Change, first: Boolean) {
    val left by remember(change) { derivedStateOf { change.part(0, Timing.ROW_LEAVES) < 1 } }
    if (left) Row(
        Modifier.inert(true).layout { row, constraints ->
            val placed = row.measure(constraints)
            change.height = placed.height.toFloat()
            layout(placed.width, 0) { placed.place(0, 0) }
        }.drawWithContent {
            val at = Timing.both.transform(change.part(0, Timing.ROW_LEAVES))
            translate(left = -Timing.away.toPx() * at) { clipRect(right = size.width * (1 - at)) { this@drawWithContent.drawContent() } }
        }.lineAbove(!first).fillMaxWidth().heightIn(min = 68.dp),
        Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
    ) {
        Planet(change.account.network, 32.dp, sketch = change.account.snapshot == null)
        Identified(change.who, always = false)
    }
}

private fun WalletModel.openAccount(page: Page, account: Account) =
    open(if (page.screen.sample) Screen.SAMPLE_ACCOUNT else Screen.ACCOUNT, ID to account.id)

@Composable
private fun AccountRow(model: WalletModel, page: Page, account: Account, first: Boolean, modifier: Modifier, openFile: (String) -> Unit) {
    val quiet = LocalPalette.current.quiet
    val who = model.identity(page, account)
    val height = if (!page.screen.sample) 68.dp else if (account.coins.size > 1) 73.dp else 58.dp
    Row(
        modifier.lineAbove(!first).press(row = beyond) { model.openAccount(page, account) }
            .fillMaxWidth().heightIn(min = height),
        Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
    ) {
        Planet(account.network, 32.dp, sketch = account.snapshot == null)
        Sides(
            Modifier.weight(1f).padding(vertical = if (account.snapshot == null && !who.twin) 0.dp else 5.dp), gap = 8.dp,
            start = { Identified(who, "Open ${who.spoken}", always = false) },
            end = {
                Column(Modifier, if (account.snapshot == null) Arrangement.spacedBy((-4).dp) else Arrangement.Top, Alignment.End) {
                    if (account.snapshot == null) {
                        Quiet(NO_BALANCE, Type.small, Modifier.padding(top = 8.dp))
                        val spoken = "Open a balance file for ${who.spoken}"
                        Link("Open file", { openFile(account.id) }, enabled = !model.opening, spoken = spoken)
                    } else if (page.screen.sample) {
                        Amount(worth(account.coins), model.hidden(page), Type.strong)
                        for (balance in account.coins) Amount(balance.shown(), model.hidden(page), Type.tight, quiet)
                    } else {
                        for (balance in account.coins) Amount(balance.shown(), model.hidden(page))
                    }
                }
            },
        )
    }
}

/** The field that says whether a coin is open. */
private fun opened(coin: CoinTotal) = "open ${coin.total.symbol}"

/** The accounts below a coin while they are uncovered or covered again. */
private class Fold(motion: Motion, open: Boolean) {
    val clock = Clock(motion, if (open) 1f else 0f)
    var height = 0f

    /** How far what follows still is from its place. */
    val rest get() = height * (clock.at - clock.goal)
}

/** A coin, which opens to show the accounts it is in. */
@Composable
private fun CoinRow(model: WalletModel, page: Page, coin: CoinTotal, fold: Fold, first: Boolean, modifier: Modifier) {
    val key = opened(coin)
    val open = page[key].isNotEmpty()
    val holders = coin.holdings.size
    val turn = {
        page[key] = if (open) "" else "yes"
        page.slip(model.motion, Timing.COIN)
        fold.clock.turn(if (open) 0f else 1f, Timing.COIN)
    }
    Column(modifier.lineAbove(!first)) {
        Row(
            Modifier.press(label = if (open) "Close" else "Show accounts", row = beyond, onClick = turn)
                .semantics { stateDescription = if (open) "Open" else "Closed" }.fillMaxWidth().heightIn(min = 69.dp),
            Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
        ) {
            Token(coin.total.coin)
            Sides(
                Modifier.weight(1f).padding(vertical = 5.dp), gap = 4.dp,
                start = { Named(coin.total.name, if (holders == 1) "1 account" else "$holders accounts") },
                end = {
                    Column(horizontalAlignment = Alignment.End) {
                        Amount(coin.total.shown(), model.hidden(page))
                        Row(Modifier.heightIn(min = 21.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                            if (page.screen.sample) Amount(worth(listOf(coin.total)), model.hidden(page))
                            Arrow(Modifier.graphicsLayer { rotationZ = 180 * fold.clock.at })
                        }
                    }
                },
            )
        }
        if (open || fold.clock.moving) Column(
            Modifier.inert(!open).layout { accounts, constraints ->
                val placed = accounts.measure(constraints)
                fold.height = placed.height.toFloat()
                layout(placed.width, if (open) placed.height else 0) { placed.place(0, 0) }
            }.drawWithContent {
                uncover(0f, size.height * fold.clock.at) { this@drawWithContent.drawContent() }
            }.padding(bottom = 10.dp),
        ) {
            for (holding in coin.holdings) {
                val who = model.identity(page, holding.account)
                Holder(holding, who, model.hidden(page)) { model.openAccount(page, holding.account) }
            }
        }
    }
}

@Composable
private fun Holder(holding: Holding, who: Identity, hidden: Boolean, onOpen: () -> Unit) = Row(
    Modifier.press(row = beyond, onClick = onOpen).fillMaxWidth().heightIn(min = 48.dp),
    Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
) {
    Planet(holding.account.network, 22.dp)
    Sides(
        Modifier.weight(1f), gap = 10.dp,
        start = {
            Column(Modifier.padding(start = 2.dp).clearAndSetSemantics { contentDescription = "Open ${who.spoken}" }) {
                Text("${who.name} · ${who.network}", color = LocalPalette.current.action, style = Type.tinyStrong)
                if (who.twin) Mark(who)
            }
        },
        end = { Amount(holding.balance.shown(), hidden, Type.tinyMedium) },
    )
}

/** The wallet's name with an arrow, opening the sheet to switch or manage wallets. */
@Composable
private fun WalletSwitch(model: WalletModel, spoken: String, modifier: Modifier, words: Modifier = Modifier) {
    val color = LocalPalette.current.ink
    val name = model.activeWallet?.name ?: DEFAULT_WALLET_NAME
    Row(
        modifier.reach(y = 10.dp).press(label = "Choose wallet") { model.show(Sheet.WALLETS) }
            .spoken(spoken)
            .sizeIn(minWidth = touch, minHeight = touch).padding(vertical = 10.dp),
        Arrangement.spacedBy(5.dp), Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f, fill = false).then(words), color = color, style = Type.noteStrong)
        Sign(Icons.down, color, 16.dp)
    }
}

/** What stands in for the list when there is none. */
@Composable
private fun Blank(
    page: Page,
    title: String,
    lead: (@Composable ColumnScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) = PageFrame(page, title, top = 30.dp, lead = lead) {
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        Planet(Network.ETHEREUM, 160.dp, Modifier.padding(bottom = 20.dp), sketch = true)
        Text(title, Modifier.clearAndSetSemantics { contentDescription = title }, style = Type.title, textAlign = TextAlign.Center)
        content()
    }
}

@Composable
private fun FirstAccount(model: WalletModel, page: Page, openFile: (String) -> Unit) {
    val walletName = model.activeWallet?.name ?: DEFAULT_WALLET_NAME
    Blank(
        page, "Add your first account",
        lead = {
            Row(Modifier.heightIn(min = 28.dp), verticalAlignment = Alignment.CenterVertically) {
                WalletSwitch(model, "$walletName, no accounts yet", Modifier.weight(1f, fill = false))
            }
        },
    ) {
        Note("Use a public address to receive money, and a balance file to see your balances.", align = TextAlign.Center)
        Note(NEVER_ASKS, align = TextAlign.Center)
        ActionButton("Add account", { model.open(Screen.ADD) }, Modifier.padding(top = 24.dp))
        val below = Modifier.padding(top = 8.dp, bottom = 10.dp)
        ActionButton(fileButton(model, ""), { openFile("") }, below, Kind.OUTLINED, enabled = !model.opening)
        Link(TRY_SAMPLE, { model.open(Screen.SAMPLE) })
    }
}

/** The file is kept, because it may be readable again after an update. */
@Composable
private fun Unreadable(model: WalletModel, page: Page) = Blank(page, "Your accounts can’t be read") {
    Note(
        "The file with your saved accounts is damaged or comes from another version of Voyager. " +
            "It is still on this phone and Voyager hasn’t changed it.",
        align = TextAlign.Center,
    )
    Note(MONEY_STAYS, align = TextAlign.Center)
    ActionButton("Try again", model::load, Modifier.padding(top = 24.dp, bottom = 10.dp))
    Link("Forget saved accounts", { model.show(Sheet.FORGET) }, warn = true)
}

private const val TRY_SAMPLE = "Try the sample wallet"

/** Shown instead of the wallet when the native library or the phone's randomness fails. */
@Composable
internal fun WalletUnavailable() = PageFrame(remember { Page(Screen.HOME) }, "Wallet unavailable") {
    Box(Modifier.padding(top = 14.dp)) { Title("Wallet unavailable") }
    Note("Voyager could not start its offline wallet engine.")
}
