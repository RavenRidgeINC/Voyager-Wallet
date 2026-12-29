package com.ravenridge.voyager

import android.content.ActivityNotFoundException
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val sessionReady = nativeSessionReady
        setContent {
            VoyagerTheme {
                WalletApp(contentResolver, sessionReady)
            }
        }
    }
}

private val nativeSessionReady by lazy {
    try {
        NativeWallet.startSession()
    } catch (_: LinkageError) {
        false
    } catch (_: SecurityException) {
        false
    }
}

internal enum class Network(val id: String, val title: String) {
    ETHEREUM("ethereum", "Ethereum"),
    BASE("base", "Base"),
    BITCOIN("bitcoin", "Bitcoin"),
    SOLANA("solana", "Solana"),
    NEAR("near", "NEAR"),
    MONERO("monero", "Monero"),
}

internal data class Balance(val symbol: String, val amount: String)

internal data class Snapshot(
    val network: Network,
    val observedAt: Long,
    val balances: List<Balance>,
)

private const val MAX_SNAPSHOT_BYTES = 4096
private val snapshotTypes = arrayOf("application/json", "text/plain")

private class OpenLocalSnapshot : ActivityResultContracts.OpenDocument() {
    override fun createIntent(context: Context, input: Array<String>): Intent =
        super.createIntent(context, input)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .putExtra(Intent.EXTRA_LOCAL_ONLY, true)
}

@Composable
private fun WalletApp(resolver: ContentResolver, sessionReady: Boolean) {
    var selected by rememberSaveable { mutableStateOf(Network.ETHEREUM) }
    var imported by remember { mutableStateOf<Snapshot?>(null) }
    var hidden by rememberSaveable { mutableStateOf(false) }
    var importing by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var nativeUnavailable by remember { mutableStateOf(!sessionReady) }
    val scope = rememberCoroutineScope()
    val contract = remember { OpenLocalSnapshot() }
    val picker = rememberLauncherForActivityResult(contract) { uri ->
        if (uri == null) {
            importing = false
        } else if (!nativeUnavailable) {
            importing = true
            scope.launch {
                try {
                    imported = withContext(Dispatchers.IO) { importSnapshot(resolver, uri) }
                } catch (failure: SnapshotImportException) {
                    error = failure.message
                } catch (_: LinkageError) {
                    nativeUnavailable = true
                } finally {
                    importing = false
                }
            }
        }
    }

    val snapshot = imported ?: remember(selected, nativeUnavailable) {
        if (nativeUnavailable) null else demoSnapshot(selected)
    }
    if (nativeUnavailable || snapshot == null) {
        WalletUnavailable()
        return
    }

    PortfolioScreen(
        snapshot = snapshot,
        imported = imported != null,
        hidden = hidden,
        importing = importing,
        error = error,
        onNetwork = { selected = it },
        onToggleAmounts = { hidden = !hidden },
        onReturnToDemo = {
            error = null
            imported = null
        },
        onOpenSnapshot = {
            error = null
            importing = true
            try {
                picker.launch(snapshotTypes)
            } catch (_: ActivityNotFoundException) {
                importing = false
                error = "The Android file picker is unavailable."
            } catch (_: SecurityException) {
                importing = false
                error = "The Android file picker could not be opened."
            }
        },
    )
}

private fun demoSnapshot(network: Network): Snapshot? = try {
    parseSnapshot(NativeWallet.demo(network.id))
        .takeIf { it.network == network && it.observedAt == 0L }
} catch (_: LinkageError) {
    null
} catch (_: JSONException) {
    null
}

private class SnapshotImportException(message: String) : Exception(message)

private fun importSnapshot(resolver: ContentResolver, uri: Uri): Snapshot {
    val payload = readSnapshot(resolver, uri)
    if (!NativeWallet.validateSnapshot(payload)) {
        throw SnapshotImportException("This file is not a valid Voyager balance snapshot.")
    }
    return try {
        parseSnapshot(payload)
    } catch (_: JSONException) {
        throw SnapshotImportException("This file is not a valid Voyager balance snapshot.")
    }
}

private fun readSnapshot(resolver: ContentResolver, uri: Uri): String {
    if (uri.scheme != ContentResolver.SCHEME_CONTENT) {
        throw SnapshotImportException("Choose a local JSON file in the Android file picker.")
    }

    try {
        if (resolver.getType(uri) !in snapshotTypes) {
            throw SnapshotImportException("Choose a JSON or plain text file.")
        }
        val bytes = ByteArray(MAX_SNAPSHOT_BYTES + 1)
        var size = 0
        val stream = resolver.openInputStream(uri)
            ?: throw SnapshotImportException("The selected file could not be read.")
        stream.use { input ->
            while (size < bytes.size) {
                val count = input.read(bytes, size, bytes.size - size)
                if (count < 0) break
                if (count == 0) {
                    val next = input.read()
                    if (next < 0) break
                    bytes[size++] = next.toByte()
                } else {
                    size += count
                }
            }
        }
        if (size > MAX_SNAPSHOT_BYTES) {
            throw SnapshotImportException("Choose a file of 4,096 bytes or less.")
        }
        return Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes, 0, size)).toString()
    } catch (_: CharacterCodingException) {
        throw SnapshotImportException("The selected file must use UTF-8 text.")
    } catch (_: IOException) {
        throw SnapshotImportException("The selected file could not be read.")
    } catch (_: SecurityException) {
        throw SnapshotImportException("Android did not grant access to the selected file.")
    } catch (_: IllegalArgumentException) {
        throw SnapshotImportException("The selected file could not be opened.")
    }
}

private fun parseSnapshot(payload: String): Snapshot {
    val document = JSONObject(payload)
    if (document.getInt("version") != 1) throw JSONException("Unknown snapshot version")
    val networkId = document.getString("chain")
    val network = Network.entries.firstOrNull { it.id == networkId }
        ?: throw JSONException("Unknown network")
    val items = document.getJSONArray("balances")
    val balances = List(items.length()) { index ->
        val entry = items.getJSONObject(index)
        Balance(entry.getString("symbol"), entry.getString("amount"))
    }
    return Snapshot(network, document.getLong("observed_at"), balances)
}
