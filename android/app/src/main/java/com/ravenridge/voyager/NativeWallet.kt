package com.ravenridge.voyager

/** Public balance data only. Keep all wallet secrets outside this process. */
internal object NativeWallet {
    init {
        System.loadLibrary("voyager_android")
    }

    external fun startSession(): Boolean
    external fun demo(chain: String): String
    external fun validateSnapshot(payload: String): Boolean
}
