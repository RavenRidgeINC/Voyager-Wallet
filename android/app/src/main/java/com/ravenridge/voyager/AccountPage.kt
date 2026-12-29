package com.ravenridge.voyager

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

internal const val MONEY_STAYS = "Your money stays where it is."
internal fun fileButton(model: WalletModel, id: String) =
    if (model.opening && model.fileFor == id) "Opening balance file" else "Open a balance file"

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AccountPage(model: WalletModel, page: Page, account: Account, openFile: (String) -> Unit) =
    PageFrame(page, page.screen.title, planet = { AccountPlanet(model, page, account) }, lead = { AccountHead(model, page, account) }) {
        val sample = page.screen.sample
        val snapshot = account.snapshot
        SectionTitle("Balance") { Eye(model, page) }
        Column {
            for (coin in account.network.coins) {
                if (snapshot == null || account.coins.any { it.coin == coin }) BalanceRow(coin, account, sample, model.hidden(page))
            }
        }
        if (snapshot != null && !sample) Note(snapshot.dated("File dated"))
        if (snapshot == null) Note("Not included in totals yet.")
        if (!sample) Note("This app has no internet access, so balances come from files that voyager snapshot writes.")
        val receive = @Composable { ActionButton("Receive", { model.show(Sheet.QR, ID to account.id) }, kind = Kind.OUTLINED) }
        if (!sample) ButtonLine(Modifier.padding(top = 14.dp)) {
            ActionButton(fileButton(model, account.id), { openFile(account.id) }, enabled = !model.opening)
            if (account.address != null) receive()
        } else if (account.address != null) ButtonLine(Modifier.padding(top = 14.dp)) {
            ActionButton("Send", { if (model.hidden(page)) model.show(Sheet.REVEAL) else send(model, account) })
            receive()
        }
        if (account.address == null) {
            Note("This account has no public address.")
        } else {
            val copy = copying(model)
            SectionTitle("Public address", Modifier.padding(top = 17.dp)) { Link("Copy", { copy(account) }, before = Icons.copy) }
            Address(account.address, Modifier.padding(top = 4.dp))
        }
        if (sample) Note("Sample account · No real funds") else {
            Note("You’re only watching this account. Voyager can’t send from it.")
            FlowRow(Modifier.padding(top = 14.dp), Arrangement.spacedBy(14.dp)) {
                Link("Rename", { model.show(Sheet.RENAME, NAME to account.name).focus(NAME) })
                Link("Remove account", { model.show(Sheet.REMOVE) }, warn = true)
            }
        }
    }

private fun WalletModel.recent(account: Account, kind: Change.Kind) = recent?.takeIf { it.account.id == account.id && it.kind == kind }

/** Large text gets the line below the planet for itself. */
@Composable
private fun BoxScope.AccountPlanet(model: WalletModel, page: Page, account: Account) {
    val sketch = account.snapshot == null
    Planet(
        account.network, if (largeText) 56.dp else 88.dp,
        Modifier.align(Alignment.TopEnd).offset(y = if (largeText) (-8).dp else 14.dp)
            .globeLayer(page, share = if (sketch) 0.74f else 0.92f),
        sketch, model.recent(account, Change.Kind.FIRST_BALANCE)?.clock,
    )
}

/** Name and network on the band. The name opens the list of accounts. */
@Composable
private fun AccountHead(model: WalletModel, page: Page, account: Account) {
    val colors = LocalPalette.current
    Column(Modifier.padding(bottom = 4.dp)) {
        BackLink("Back", model::back)
        val copy = copying(model)
        // Room for the planet.
        val end = if (largeText) 0.dp else if (account.address == null) 128.dp else 82.dp
        Row(
            Modifier.uncovered(model.recent(account, Change.Kind.SWITCHED)).padding(end = end),
            Arrangement.spacedBy(2.dp), Alignment.CenterVertically,
        ) {
            Row(
                Modifier.weight(1f, fill = false).reach(y = 2.dp).press(label = "Choose account") { model.show(Sheet.SWITCH) }
                    .heightIn(min = 48.dp).padding(vertical = 2.dp),
                Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
            ) {
                Title(account.name, Modifier.weight(1f, fill = false))
                Arrow(color = colors.ink)
            }
            if (account.address != null) IconButton(Icons.copy, "Copy address", { copy(account) })
        }
        val network = account.network.title + if (page.screen.sample) " · Sample wallet" else ""
        Quiet(network, modifier = Modifier.padding(end = if (largeText) 0.dp else 105.dp))
    }
}

/** The name of the account somebody switched to comes up from behind an edge. */
private fun Modifier.uncovered(change: Change?) = if (change == null) this else drawWithContent {
    val at = Timing.out.transform(change.part(0, Timing.NAME))
    translate(top = Timing.nudge.toPx() * (1 - at)) { clipRect(bottom = size.height * at) { this@drawWithContent.drawContent() } }
}

@Composable
private fun BalanceRow(coin: String, account: Account, sample: Boolean, hidden: Boolean) = Row(
    Modifier.semantics(mergeDescendants = true) {}.lineBelow().fillMaxWidth().heightIn(min = 62.dp),
    Arrangement.spacedBy(13.dp), Alignment.CenterVertically,
) {
    val quiet = LocalPalette.current.quiet
    val balances = account.snapshot?.balances.orEmpty().filter { it.coin == coin }
    Token(coin)
    Sides(
        Modifier.weight(1f).padding(vertical = 5.dp), gap = 10.dp,
        start = { Text(coinName(coin)) },
        end = {
            Column(horizontalAlignment = Alignment.End) {
                if (balances.isEmpty()) Quiet(NO_BALANCE, Type.small)
                for (balance in balances) {
                    val part = balance.part
                    val amount = shown(balance.amount, coin)
                    if (part == null) Amount(amount, hidden, Type.balance) else Amount(amount, hidden, Type.small, quiet, after = " $part")
                }
                if (sample) Amount(remember(balances) { worth(balances) }, hidden, Type.small, quiet, after = " at sample prices")
            }
        },
    )
}
