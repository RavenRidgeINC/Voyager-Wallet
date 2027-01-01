package com.ravenridge.voyager

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.lifecycle.DEFAULT_ARGS_KEY
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewmodel.MutableCreationExtras
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import java.io.File

open class MainActivity : ComponentActivity() {
    internal open fun accountKeys(): AccountKeys = AndroidAccountKeys

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Keep addresses, balances and QR codes off screenshots and non-secure displays.
        window.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
        // The top of the screen is dark in both themes.
        enableEdgeToEdge(statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT))
        val samples = sampleAccounts
        val context = applicationContext
        val model = if (samples == null) null else viewModels<WalletModel>(
            // Any app can start this one. Android would fill the saved state in with what that app sends along.
            extrasProducer = { MutableCreationExtras(defaultViewModelCreationExtras).apply { set(DEFAULT_ARGS_KEY, Bundle()) } },
        ) {
            val store = AccountStore(File(context.noBackupFilesDir, "accounts.json"), accountKeys())
            viewModelFactory { initializer { WalletModel(createSavedStateHandle(), store, context.contentResolver, samples) } }
        }.value
        setContent {
            VoyagerTheme {
                if (model == null) WalletUnavailable() else WalletApp(model)
            }
        }
    }
}

/** Empty when the phone's randomness or the native library does not work. Nothing else starts then. */
private val sampleAccounts by lazy { if (nativeSessionReady()) loadSampleAccounts() else null }

private fun nativeSessionReady() = try {
    NativeWallet.startSession()
} catch (_: LinkageError) {
    false
} catch (_: SecurityException) {
    false
}
