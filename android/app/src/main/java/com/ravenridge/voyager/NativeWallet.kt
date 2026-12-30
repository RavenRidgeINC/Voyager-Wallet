package com.ravenridge.voyager

/** Public balance data only. Keep all wallet secrets outside this process. */
internal object NativeWallet {
    init {
        System.loadLibrary("voyager_android")
    }

    external fun startSession(): Boolean
    external fun demo(chain: String): String
    external fun validateSnapshot(payload: String): Boolean

    /** The sample wallet: `[{"id","name","chain","address"}]`. */
    external fun sampleAccounts(): String

    /** `{"secret":bool,"chains":["base"],"problem":null|"unrecognized"|"checksum"}`. */
    external fun inspectAddress(text: String): String

    /** The checked address, or an empty string if it does not belong to this network. */
    external fun normalizeAddress(chain: String, text: String): String

    /** 0 different, 1 the same, 2 a lookalike. */
    external fun compareAddresses(chain: String, first: String, second: String): Int

    /**
     * Short forms such as `0x5290…9EE7`, in the same order. Addresses and results are separated by spaces.
     * Different addresses in the list never look the same. An empty string if the list is too long.
     */
    external fun previews(addresses: String): String

    /** `{"amount","remaining","fee","fee_symbol"}` or `{"error"}`. Sample balances and fixed fees. */
    external fun preview(chain: String, symbol: String, amount: String): String

    /** Native sample review including the checked recipient and all affected balances. Empty on rejection. */
    external fun review(chain: String, account: String, to: String, symbol: String, amount: String): String

    /** The most the sample account can send, or an empty string. */
    external fun most(chain: String, symbol: String): String

    /** The fixed fee in the network's own coin, also when the sample account cannot pay it, or an empty string. */
    external fun fee(chain: String, symbol: String): String

    /** Sample value in US cents, or -1. */
    external fun sampleCents(symbol: String, amount: String): Long

    /** Exact sum of decimal amounts separated by spaces, or an empty string. */
    external fun sum(amounts: String): String

    /** `1240.75` becomes `1,240.75`. */
    external fun grouped(amount: String): String

    /** Modules row by row as `0` and `1`, or an empty string. The side is the square root of the length. */
    external fun qr(text: String): String

    /**
     * Shapes in painting order, centred on 0,0. Each one is
     * `alpha, width (0 fills), closed, point count, x, y, x, y…`. Nothing hides what lies behind.
     */
    external fun planet(
        chain: String,
        radius: Float,
        spin: Float,
        /** 0 is a pencil sketch, 1 a finished engraving. */
        known: Float,
        dark: Boolean,
        hand: Int,
    ): FloatArray
}
