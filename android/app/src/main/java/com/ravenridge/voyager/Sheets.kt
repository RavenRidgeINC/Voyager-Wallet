package com.ravenridge.voyager

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

internal const val ALL_NETWORKS = "All networks"

/** What lies over a page. */
@Composable
internal fun PanelSheet(model: WalletModel, panel: Panel, openFile: (String) -> Unit) {
    val page = panel.page
    val accounts = model.accounts(page)
    val account = (model.account(page) ?: panel.account).also { panel.account = it }
    when (panel.sheet) {
        Sheet.FILTER -> BottomSheet(model, panel, "Filter by network") {
            val choose = { only: String ->
                model.close()
                page[ONLY] = only
            }
            val only = accounts.networks.firstOrNull { it.id == page[ONLY] }
            Item({ choose("") }, only == null, 54.dp) { Text(ALL_NETWORKS, Modifier.weight(1f)) }
            for (network in accounts.networks) Item({ choose(network.id) }, only == network, 54.dp) {
                Planet(network, 26.dp)
                Text(network.title, Modifier.weight(1f))
            }
        }
        Sheet.SWITCH -> BottomSheet(model, panel, "Choose account") {
            for (other in accounts) AccountItem(other, other.id == page[ID]) {
                if (other.id == page[ID]) model.close() else model.switch(page, other)
            }
        }
        Sheet.FROM -> BottomSheet(model, panel, "Send from") {
            for (other in accounts) if (other.address != null) AccountItem(other, other.id == page[ID]) { sendFrom(model, page, other) }
        }
        Sheet.COIN -> BottomSheet(model, panel, "Choose coin") {
            for (balance in account?.coins.orEmpty()) Item({ sendCoin(model, page, balance.coin) }, balance.coin == page[COIN]) {
                Text(balance.shown().text, Modifier.weight(1f))
            }
        }
        Sheet.RECEIVE -> Receive(model, panel, accounts)
        Sheet.QR -> model.account(page, panel[ID])?.let { Code(model, panel, it) }
        Sheet.OLDER -> OlderFile(model, panel)
        Sheet.RENAME -> if (account != null) Rename(model, panel, account)
        Sheet.REMOVE -> if (account != null) BottomSheet(model, panel, "Remove ${account.name}?") {
            Note("This removes the account from Voyager. $MONEY_STAYS")
            Answers("Remove account", { model.remove(account.id) }, model::close, Kind.DANGER, enabled = !model.saving)
        }
        Sheet.FORGET -> BottomSheet(model, panel, "Forget everything?") {
            Note("This deletes every account, address and balance from this phone. $MONEY_STAYS")
            Answers("Forget everything", model::forgetEverything, model::close, Kind.DANGER, enabled = !model.saving)
        }
        Sheet.REVEAL -> BottomSheet(model, panel, "Show amounts?") {
            Note("The sample fee calculator shows the amount, fee and remaining balance.")
            Answers("Show amounts and continue", {
                model.hide(page, false)
                send(model, account ?: accounts.first())
            }, model::close)
        }
        Sheet.FILE -> OpenedFile(model, panel)
        Sheet.PROBLEM -> if (panel.problem != null) ProblemSheet(model, panel, panel.problem, openFile)
    }
}

/** Something did not work and nothing was changed. */
@Composable
private fun ProblemSheet(model: WalletModel, panel: Panel, problem: Problem, openFile: (String) -> Unit) =
    BottomSheet(model, panel, problem.title) {
        Note(problem.text, warn = true)
        val below = Modifier.padding(top = 14.dp)
        if (problem.another) ActionButton("Choose another file", { openFile(model.fileFor) }, below, enabled = !model.opening)
        else ActionButton("Close", model::close, below, Kind.OUTLINED)
    }

@Composable
private fun Answers(yes: String, onYes: () -> Unit, onNo: () -> Unit, kind: Kind = Kind.MAIN, enabled: Boolean = true) {
    ActionButton(yes, onYes, Modifier.padding(top = 14.dp), kind, enabled = enabled)
    ActionButton("Cancel", onNo, Modifier.padding(top = 8.dp), Kind.OUTLINED)
}

@Composable
private fun RowScope.AccountLine(account: Account) {
    Planet(account.network, 32.dp, sketch = account.snapshot == null)
    Named(account.name, account.network.title, Modifier.weight(1f))
}

@Composable
private fun AccountItem(account: Account, chosen: Boolean? = null, onChoose: () -> Unit) = Item(onChoose, chosen) { AccountLine(account) }

@Composable
private fun Receive(model: WalletModel, panel: Panel, accounts: List<Account>) = BottomSheet(model, panel, "Receive") {
    val copy = copying(model)
    val listed = accounts.filter { it.address != null }.sortedBy { it.network.title }
    if (panel.page.screen.sample) MadeUp()
    for ((index, account) in listed.withIndex()) {
        val open: () -> Unit = { model.show(Sheet.QR, ID to account.id) }
        Row(Modifier.lineBelow(index < listed.lastIndex), verticalAlignment = Alignment.CenterVertically) {
            Item(open, height = 65.dp, inset = 0.dp, modifier = Modifier.weight(1f)) { AccountLine(account) }
            IconButton(Icons.copy, "Copy ${account.name} address", { copy(account) })
            IconButton(Icons.qr, "QR code for ${account.name}", open)
        }
    }
}

/** Nobody may pay into a made-up account. */
@Composable
private fun MadeUp() = Quiet("These addresses are made up.", Type.note, Modifier.padding(bottom = 10.dp))

@Composable
private fun Code(model: WalletModel, panel: Panel, account: Account) {
    val address = account.address ?: return
    val network = account.network
    BottomSheet(model, panel, "Receive on ${network.title}", onBack = if (panel.page[ID].isEmpty()) model::back else null) {
        if (panel.page.screen.sample) MadeUp()
        val copy = copying(model)
        val modules = remember(address) { NativeWallet.qr(address) }
        Column(Modifier.align(Alignment.CenterHorizontally), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(account.name, style = Type.strong, textAlign = TextAlign.Center)
            if (modules.isNotEmpty()) QrPicture(modules, "QR code of the address below", Modifier.padding(top = 6.dp, bottom = 12.dp))
            Address(address, align = TextAlign.Center)
        }
        if (!panel.page.screen.sample) {
            val coins = network.coins.joinToString(" or ")
            Note("Only send $coins on ${network.title} to this address. Anything else could be lost.", warn = true)
        }
        ActionButton("Copy address", { copy(account) }, Modifier.padding(top = 14.dp), icon = Icons.copy)
    }
}

@Composable
private fun Rename(model: WalletModel, panel: Panel, account: Account) = BottomSheet(model, panel, "Rename account") {
    val name = panel.typedName
    NameField(panel, problem = "Enter a name.".takeIf { name.isEmpty() && panel.tried(NAME) })
    val save = { if (name.isEmpty()) panel.setTried(NAME) else model.rename(account.id, name) }
    ActionButton("Save name", save, Modifier.padding(top = 14.dp), enabled = !model.saving)
}

/** Where a balance file belongs. It names a network and a time but no address. */
@Composable
private fun OpenedFile(model: WalletModel, panel: Panel) {
    val snapshot = remember { parseSnapshot(panel[FILE]) }
    // Once it was used, the sheet still shows the choice there was.
    val matching = remember { model.accounts.orEmpty().filter { it.network == snapshot.network } }
    BottomSheet(model, panel, "${snapshot.network.title} balance") {
        for (balance in snapshot.balances) Entry(balance.part?.let { "${balance.coin}, $it" } ?: balance.coin) {
            Amount(shown(balance.amount, balance.coin), model.hidden(panel.page), Type.amountMedium)
        }
        Note(snapshot.dated("Reported"))
        Note(if (matching.isEmpty()) "Open as a new account." else "Open as a new account or update a matching account.")
        val add = { model.add(snapshot.network, null, snapshot = snapshot) }
        ActionButton("New account without an address", add, Modifier.padding(top = 14.dp), enabled = !model.saving)
        for (account in matching) AccountItem(account) { model.attach(account.id, snapshot) }
    }
}

/** The balance of an account and a file that is older, or whose date is wrong. Coming from the list of accounts, back leads to it. */
@Composable
private fun OlderFile(model: WalletModel, panel: Panel) {
    // Once the file was used, the sheet still shows both.
    val account = remember { model.account(panel.page, panel[ID]) }
    val file = remember { parseSnapshot(panel[FILE]) }
    if (account?.snapshot == null) return
    val future = remember { file.inFuture }
    val title = if (future) "Date in the future" else "This file is older"
    BottomSheet(model, panel, title, onBack = if (model.fileFor.isEmpty()) model::back else null) {
        val hidden = model.hidden(panel.page)
        Reading(account.name, account.snapshot, hidden, Modifier.padding(top = 8.dp, bottom = 12.dp))
        Reading("Balance file", file, hidden, Modifier.lineAbove().padding(top = 13.dp, bottom = 8.dp))
        ActionButton(if (future) "Keep current balance" else "Keep newer balance", model::close, Modifier.padding(top = 14.dp))
        val replace = { model.attach(account.id, file, anyway = true) }
        ActionButton(if (future) "Use this file" else "Use older file", replace, Modifier.padding(top = 8.dp), Kind.OUTLINED, enabled = !model.saving)
    }
}

@Composable
private fun Reading(label: String, snapshot: Snapshot, hidden: Boolean, modifier: Modifier) =
    Column(modifier.fillMaxWidth().semantics(mergeDescendants = true) {}) {
        Text(label, style = Type.strong)
        Quiet(minute(snapshot.observedAt), Type.note, Modifier.padding(top = 2.dp, bottom = 6.dp))
        for (balance in snapshot.balances) Amount(balance.shown(), hidden, Type.reading, align = TextAlign.Start)
    }
