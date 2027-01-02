package com.ravenridge.voyager

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

private const val ADDRESS = "address"
private const val NETWORK = "network"

@Composable
internal fun AddAccount(model: WalletModel, page: Page) = PageFrame(page, page.screen.title, lead = {
    BackLink("Back", model::back)
    Title(page.screen.title)
}) {
    // Once the account is saved, the page stays as it is until it is gone.
    val wallets = remember { arrayOf(emptyList<Wallet>()) }
    val activeWalletId = remember { arrayOf("") }
    if (page === model.page) {
        wallets[0] = model.wallets.orEmpty()
        activeWalletId[0] = model.activeWalletId
    }
    val address = page[ADDRESS]
    val seen = remember(address) { inspect(address) }
    val twins = remember(address, wallets[0], activeWalletId[0]) {
        seen.networks.mapNotNull { findTwin(it, address.compact(), wallets[0], activeWalletId[0]) }
    }
    val free = seen.networks - twins.map { it.account.network }.toSet()
    // Nobody has to know the network first. We only ask when an address fits several, even if it is already saved on all but one.
    val several = seen.networks.size > 1
    val network = if (several) free.firstOrNull { it.id == page[NETWORK] } else free.singleOrNull()
    val problem = when {
        address.isBlank() -> "Enter a public address.".takeIf { page.tried(ADDRESS) }
        twins.isNotEmpty() && free.isEmpty() -> alreadyAdded(twins, activeWalletId[0])
        !page.tried(ADDRESS) || seen.networks.isNotEmpty() -> null
        '.' in address && NativeWallet.normalizeAddress(Network.NEAR.id, address).isNotEmpty() -> "NEAR names need to end in .near or .tg."
        else -> "Check the address. It may be mistyped or cut off."
    }
    Column(Modifier.padding(top = 16.dp)) {
        PageField(
            page, ADDRESS, "Public address", Input.ADDRESS, problem,
            placeholder = "Paste an address", onChange = { page.setTried(NETWORK, false) },
        )
    }
    if (!several && seen.networks.isNotEmpty()) {
        Row(
            Modifier.padding(top = 12.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
        ) {
            Planet(seen.networks[0], 32.dp)
            Text(seen.networks[0].title)
        }
    } else if (free.isNotEmpty()) {
        Heading("Which network?", Modifier.padding(top = 14.dp))
        Column(Modifier.padding(top = 4.dp).selectableGroup()) {
            for ((index, option) in seen.networks.withIndex()) {
                val match = twins.firstOrNull { it.account.network == option }
                val taken = match?.let {
                    if (it.wallet.id == activeWalletId[0]) "Already added" else "Already added in ${it.wallet.name}"
                }
                Option(option.title, option == network, taken, index == 0, { Planet(option, 32.dp) }) { page[NETWORK] = option.id }
            }
        }
        if (network == null && page.tried(NETWORK)) Note("Choose a network to continue.", warn = true)
    }
    Column(Modifier.padding(top = 16.dp)) { NameField(page, optional = true, placeholder = "Use the network name") }
    Note("$NEVER_ASKS Accounts are saved on this phone only.")
    ActionButton(
        "Add account",
        {
            page.setTried(ADDRESS)
            page.setTried(NETWORK)
            val checked = network?.let { NativeWallet.normalizeAddress(it.id, address.compact()) }.orEmpty()
            if (free.isEmpty()) page.focus(ADDRESS)
            if (network != null && checked.isNotEmpty()) model.add(network, checked, page.typedName)
        },
        Modifier.padding(top = 14.dp), enabled = !model.saving,
    )
}

/** The same address on other networks is another account, so all of its networks have to be taken. */
private fun alreadyAdded(twins: List<FoundAccount>, activeWalletId: String): String {
    if (twins.size == 1) return alreadyAdded(twins[0], activeWalletId)
    val names = twins.map { found ->
        if (found.wallet.id == activeWalletId) found.account.network.title
        else "${found.account.network.title} (${found.wallet.name})"
    }
    return "You already added this address on ${names.dropLast(1).joinToString()} and ${names.last()}."
}
