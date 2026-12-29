package com.ravenridge.voyager

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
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
    val accounts = model.accounts.orEmpty()
    val address = page[ADDRESS]
    val seen = remember(address) { inspect(address) }
    // Nobody has to know the network first. We only ask when an address fits several.
    val network = seen.networks.singleOrNull() ?: seen.networks.firstOrNull { it.id == page[NETWORK] }
    val twin = network?.let { twin(it, address.compact(), accounts) }
    val problem = when {
        address.isBlank() -> "Enter a public address.".takeIf { page.tried(ADDRESS) }
        twin != null -> alreadyAdded(twin)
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
    if (seen.networks.size == 1) {
        Row(
            Modifier.padding(top = 12.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
        ) {
            Planet(seen.networks[0], 32.dp)
            Text(seen.networks[0].title)
        }
    } else if (seen.networks.size > 1) {
        Heading("Which network?", Modifier.padding(top = 14.dp))
        ButtonLine(Modifier.padding(top = 8.dp), gap = 10.dp, even = true) {
            for (option in seen.networks) Option(option.title, option == network, { Planet(option, 32.dp) }) { page[NETWORK] = option.id }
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
            if (seen.networks.isEmpty()) page.focus(ADDRESS)
            if (network != null && checked.isNotEmpty() && twin == null) model.add(network, checked, page.typedName)
        },
        Modifier.padding(top = 14.dp), enabled = !model.saving,
    )
}
