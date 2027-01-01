package com.ravenridge.voyager

/** Addresses that pass the checks and belong to nobody we know of. Only for trying things out. */
internal fun samplePayee(network: Network): String = when (network) {
    Network.ETHEREUM, Network.BASE, Network.ARBITRUM, Network.OPTIMISM, Network.POLYGON -> "0x0000000000000000000000000000000000000b0b"
    Network.BITCOIN -> "bc1qsamplepayeeqqqqqqqqqqqqqqqqqqqqqrxurnq"
    Network.SOLANA -> "FriendPayee11111111111111111111111111111111"
    Network.NEAR -> "sample-friend.near"
    Network.MONERO -> "" // The sample account has no address to send from.
}

/** What a scammer would make of it: the same ends with another middle. */
internal fun fakePayee(network: Network): String {
    // A second valid SegWit example with the same prefix and a different checksum.
    if (network == Network.BITCOIN) return "bc1qsamplepayeeqqqqqqqqqqqqqqyqqqqqqjpvlgp"
    val real = samplePayee(network)
    return if (network == Network.NEAR) real.replace("friend", "frlend") else real.replaceRange(real.length / 2, real.length / 2 + 2, "a7")
}

/** What the text in the To field turned out to be. */
internal sealed interface Recipient {
    data object Missing : Recipient
    data class Wrong(val problem: String) : Recipient

    /** [twin] is an address it looks like and isn't, and [whose] says which one. */
    data class Usable(val address: String, val twin: String? = null, val whose: String = "") : Recipient
}

internal fun recipient(from: Account, text: String): Recipient {
    if (text.isBlank()) return Recipient.Missing
    val network = from.network
    // A pasted address may have spaces in it. A name on NEAR never has: without the spaces, separate words would become somebody's name.
    val typed = if (network == Network.NEAR) text.trim() else text.compact()
    val known = listOf(samplePayee(network) to "Example address", from.address.orEmpty() to from.name)
    val likeness = { real: String -> NativeWallet.compareAddresses(network.id, real, typed) }
    if (likeness(from.address.orEmpty()) == 1) return Recipient.Wrong("Use a different address from the sending account.")
    val address = NativeWallet.normalizeAddress(network.id, typed)
    if (address.isEmpty()) {
        val other = inspect(text).networks.firstOrNull()
        return Recipient.Wrong(
            if (other == null) "Check the ${network.title} address. It may be mistyped or cut off."
            else "This address is on ${other.title}. ${from.name} is on ${network.title}.",
        )
    }
    if (network == Network.BITCOIN && address == fakePayee(network)) {
        return Recipient.Usable(address, samplePayee(network), "Example address")
    }
    val twin = known.firstOrNull { likeness(it.first) == 2 }
    return Recipient.Usable(address, twin?.first, twin?.second.orEmpty())
}
