package com.ravenridge.voyager

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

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
            for (other in accounts) AccountItem(model, panel, other, "Choose", other.id == page[ID]) {
                if (other.id == page[ID]) model.close() else model.switch(page, other)
            }
        }
        Sheet.FROM -> BottomSheet(model, panel, "Send from") {
            for (other in accounts) if (other.address != null) {
                AccountItem(model, panel, other, "Send from", other.id == page[ID]) { sendFrom(model, page, other) }
            }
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
        Sheet.REMOVE -> if (account != null) Remove(model, panel, account)
        Sheet.FORGET -> BottomSheet(model, panel, "Forget everything?") {
            Note("This deletes every wallet, account, address and balance from this phone. $MONEY_STAYS")
            Answers("Forget everything", model::forgetEverything, model::close, Kind.DANGER, enabled = !model.saving)
        }
        Sheet.WALLETS -> WalletsSheet(model, panel)
        Sheet.NEW_WALLET -> NewWalletSheet(model, panel)
        Sheet.WALLET_SETTINGS -> WalletSettingsSheet(model, panel)
        Sheet.RENAME_WALLET -> RenameWalletSheet(model, panel)
        Sheet.REMOVE_WALLET -> RemoveWalletSheet(model, panel)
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

@Composable
private fun ProblemSheet(model: WalletModel, panel: Panel, problem: Problem, openFile: (String) -> Unit) =
    BottomSheet(model, panel, problem.title) {
        Note(problem.text, warn = true)
        val below = Modifier.padding(top = 14.dp)
        if (problem.another) ActionButton("Choose another file", { openFile(model.fileFor) }, below, enabled = !model.opening)
        else ActionButton("Close", model::close, below, Kind.OUTLINED)
    }

@Composable
private fun Answers(
    yes: String, onYes: () -> Unit, onNo: () -> Unit, kind: Kind = Kind.MAIN, enabled: Boolean = true, spoken: String? = null,
) {
    ActionButton(yes, onYes, Modifier.padding(top = 14.dp), kind, enabled = enabled, spoken = spoken)
    ActionButton("Cancel", onNo, Modifier.padding(top = 8.dp), Kind.OUTLINED)
}

/**
 * An account to choose from. A screen reader says what that [does]. If the text needs the room, first the check mark goes and then the
 * planet. The text is never cut off.
 */
@Composable
private fun AccountItem(model: WalletModel, panel: Panel, account: Account, does: String, chosen: Boolean? = null, onChoose: () -> Unit) {
    val who = remember { model.identity(panel.page, account) }
    val row = if (chosen == null) Modifier else Modifier.semantics { selected = chosen }
    Layout(
        content = {
            Identified(who, "$does ${who.spoken}")
            Planet(account.network, 32.dp, sketch = account.snapshot == null)
            if (chosen == true) Sign(Icons.check, LocalPalette.current.action)
        },
        modifier = row.press(row = 0.dp, onClick = onChoose).fillMaxWidth().padding(8.dp),
    ) { parts, constraints ->
        val (gap, enough) = 10.dp.roundToPx() to 150.sp.roundToPx()
        val signs = parts.drop(1).map { it.measure(Constraints()) }
        val wanted = maxOf(enough, parts[0].maxIntrinsicWidth(Constraints.Infinity))
        val room = { shown: List<Placeable> -> constraints.maxWidth - shown.sumOf { it.width + gap } }
        val shown = if (room(signs) >= wanted) signs else signs.take(if (room(signs.take(1)) >= enough) 1 else 0)
        val text = parts[0].measure(Constraints(maxWidth = room(shown)))
        val height = maxOf(text.height, shown.maxOfOrNull { it.height } ?: 0)
        layout(constraints.maxWidth, height) {
            val start = if (shown.isEmpty()) 0 else shown[0].width + gap
            text.placeRelative(start, (height - text.height) / 2)
            shown.forEachIndexed { index, sign ->
                sign.placeRelative(if (index == 0) 0 else constraints.maxWidth - sign.width, (height - sign.height) / 2)
            }
        }
    }
}

@Composable
private fun Remove(model: WalletModel, panel: Panel, account: Account) {
    // Once it is gone, the sheet still shows which one it was.
    val who = remember { model.identity(panel.page, account) }
    BottomSheet(model, panel, "Remove ${who.name}?", spoken = "Remove ${who.spoken}?") {
        Quiet(who.network, Type.small)
        Mark(who)
        Note("This removes the account from Voyager. $MONEY_STAYS")
        val remove = { model.remove(account.id) }
        Answers("Remove account", remove, model::close, Kind.DANGER, enabled = !model.saving, spoken = "Remove account, ${who.spoken}")
    }
}

@Composable
private fun Receive(model: WalletModel, panel: Panel, accounts: List<Account>) = BottomSheet(model, panel, "Receive") {
    if (panel.page.screen.sample) MadeUp()
    for (account in accounts.filter { it.address != null }.sortedBy { it.network.title }) {
        AccountItem(model, panel, account, "Show address and QR code for") { model.show(Sheet.QR, ID to account.id) }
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
        val spoken = "Copy address for ${model.identity(panel.page, account).spoken}"
        ActionButton("Copy address", { copy(account) }, Modifier.padding(top = 14.dp), icon = Icons.copy, spoken = spoken)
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
    // Once it was used, the sheet still shows the choice there was. From an account there is none.
    val only = remember { model.account(panel.page, model.fileFor) }
    val matching = remember { model.accounts(panel.page).filter { it.network == snapshot.network } }
    BottomSheet(model, panel, "${snapshot.network.title} balance") {
        for (balance in snapshot.balances) Entry(balance.part?.let { "${balance.coin}, $it" } ?: balance.coin) {
            Amount(shown(balance.amount, balance.coin), model.hidden(panel.page), Type.amountMedium)
        }
        Note(snapshot.dated("Reported"))
        if (only != null) {
            UseFor(model, panel, only, snapshot)
            return@BottomSheet
        }
        Note(if (matching.isEmpty()) "Open as a new account." else "Open as a new account or update a matching account.")
        val add = { model.add(snapshot.network, null, snapshot = snapshot) }
        ActionButton("New account without an address", add, Modifier.padding(top = 14.dp), enabled = !model.saving)
        for (account in matching) AccountItem(model, panel, account, "Use balance file for") { model.attach(account.id, snapshot) }
    }
}

/** A file that was opened from an account is for that one. */
@Composable
private fun UseFor(model: WalletModel, panel: Panel, account: Account, snapshot: Snapshot) {
    val who = remember { model.identity(panel.page, account) }
    Note("Nothing in the file says whose balance it is.")
    Identified(who, modifier = Modifier.padding(top = 14.dp))
    val use = { model.attach(account.id, snapshot) }
    ActionButton("Use it for ${who.name}", use, Modifier.padding(top = 14.dp), enabled = !model.saving, spoken = "Use it for ${who.spoken}")
}

/** The balance of an account and a file that is older, or whose date is wrong. */
@Composable
private fun OlderFile(model: WalletModel, panel: Panel) {
    // Once the file was used, the sheet still shows both.
    val account = remember { model.account(panel.page, panel[ID]) }
    val file = remember { parseSnapshot(panel[FILE]) }
    if (account?.snapshot == null) return
    val future = remember { file.inFuture }
    val title = if (future) "Date in the future" else "This file is older"
    val who = remember { model.identity(panel.page, account) }
    val (keep, take) = if (future) "Keep current balance" to "Use this file" else "Keep newer balance" to "Use older file"
    BottomSheet(model, panel, title, onBack = model::back) {
        val hidden = model.hidden(panel.page)
        Reading(account.snapshot, hidden, Modifier.padding(top = 8.dp, bottom = 12.dp)) { Identified(who) }
        Reading(file, hidden, Modifier.lineAbove().padding(top = 13.dp, bottom = 8.dp)) { Text("Balance file", style = Type.strong) }
        ActionButton(keep, model::close, Modifier.padding(top = 14.dp), spoken = "$keep for ${who.spoken}")
        val replace = { model.attach(account.id, file, anyway = true) }
        val below = Modifier.padding(top = 8.dp)
        ActionButton(take, replace, below, Kind.OUTLINED, enabled = !model.saving, spoken = "$take for ${who.spoken}")
    }
}

@Composable
private fun Reading(snapshot: Snapshot, hidden: Boolean, modifier: Modifier, whose: @Composable () -> Unit) =
    Column(modifier.fillMaxWidth().semantics(mergeDescendants = true) {}) {
        whose()
        Quiet(minute(snapshot.observedAt), Type.note, Modifier.padding(top = 2.dp, bottom = 6.dp))
        for (balance in snapshot.balances) Amount(balance.shown(), hidden, Type.reading, align = TextAlign.Start)
    }

@Composable
private fun WalletsSheet(model: WalletModel, panel: Panel) {
    val wallets = model.wallets.orEmpty()
    BottomSheet(model, panel, "Wallets") {
        for (wallet in wallets) {
            val open = wallet.id == model.activeWalletId
            Item({ model.switchWallet(wallet.id) }, chosen = open) {
                Named(wallet.name, accountCount(wallet.accounts.size), Modifier.weight(1f))
            }
        }
        Column(Modifier.fillMaxWidth().padding(top = 8.dp).lineAbove().padding(top = 14.dp)) {
            if (wallets.size < MAX_WALLETS) {
                ActionButton("New wallet", { model.show(Sheet.NEW_WALLET).focus(NAME) }, icon = Icons.add, enabled = !model.saving)
            } else {
                Note("Voyager can hold $MAX_WALLETS wallets. Remove one first.")
            }
            ActionButton("Wallet settings", { model.show(Sheet.WALLET_SETTINGS) }, Modifier.padding(top = 8.dp), Kind.OUTLINED)
        }
    }
}

@Composable
private fun NewWalletSheet(model: WalletModel, panel: Panel) {
    val suggested = remember { freeWalletName(model.wallets.orEmpty()) }
    BottomSheet(model, panel, "New wallet", onBack = model::back) {
        NameField(panel, optional = true, placeholder = suggested, label = "Wallet name")
        ActionButton(
            "Create wallet",
            { model.createWallet(panel.typedName) },
            Modifier.padding(top = 14.dp),
            enabled = !model.saving,
        )
    }
}

@Composable
private fun WalletSettingsSheet(model: WalletModel, panel: Panel) {
    val wallet = model.activeWallet ?: return
    val only = model.wallets.orEmpty().size <= 1
    BottomSheet(model, panel, "Wallet settings", onBack = model::back) {
        Named(wallet.name, accountCount(wallet.accounts.size), Modifier.padding(bottom = 14.dp))
        ActionButton("Rename wallet", { model.show(Sheet.RENAME_WALLET, NAME to wallet.name).focus(NAME) }, kind = Kind.OUTLINED)
        if (only) {
            Note("This is the only wallet, so it can’t be removed.")
        } else {
            Link("Remove wallet", { model.show(Sheet.REMOVE_WALLET) }, Modifier.padding(top = 6.dp), warn = true)
        }
    }
}

@Composable
private fun RenameWalletSheet(model: WalletModel, panel: Panel) {
    val wallet = remember { model.activeWallet } ?: return
    BottomSheet(model, panel, "Rename wallet", onBack = model::back) {
        val name = panel.typedName
        NameField(panel, label = "Wallet name", problem = "Enter a name.".takeIf { name.isEmpty() && panel.tried(NAME) })
        val save = { if (name.isEmpty()) panel.setTried(NAME) else model.renameWallet(wallet.id, name) }
        ActionButton("Save name", save, Modifier.padding(top = 14.dp), enabled = !model.saving)
    }
}

@Composable
private fun RemoveWalletSheet(model: WalletModel, panel: Panel) {
    // Once it is gone, the sheet still shows which one it was.
    val wallet = remember { model.activeWallet } ?: return
    val count = wallet.accounts.size
    val detail = when (count) {
        0 -> "This removes the wallet from Voyager. It has no accounts. $MONEY_STAYS"
        1 -> "This removes the wallet and 1 account from Voyager. $MONEY_STAYS"
        else -> "This removes the wallet and $count accounts from Voyager. $MONEY_STAYS"
    }
    BottomSheet(model, panel, "Remove ${wallet.name}?", onBack = model::back) {
        Note(detail)
        Answers("Remove wallet", { model.removeWallet(wallet.id) }, model::close, Kind.DANGER, enabled = !model.saving)
    }
}
