package com.ravenridge.voyager

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.result.contract.ActivityResultContracts
import org.json.JSONException
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException

private const val MAX_SNAPSHOT_BYTES = 4096

/** How long another app may take to hand over a file, in milliseconds. */
internal const val FILE_LIMIT = 15_000L
internal const val FILE_UNREAD = "The selected file could not be read."
internal val snapshotTypes = arrayOf("application/json", "text/plain")

internal class OpenLocalSnapshot : ActivityResultContracts.OpenDocument() {
    override fun createIntent(context: Context, input: Array<String>): Intent =
        super.createIntent(context, input)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .putExtra(Intent.EXTRA_LOCAL_ONLY, true)
}

internal fun importSnapshot(resolver: ContentResolver, uri: Uri): Snapshot {
    val payload = readSnapshot(resolver, uri)
    return try {
        checkedSnapshot(payload)
    } catch (_: JSONException) {
        throw WalletException("This isn’t a Voyager balance file. Nothing changed.")
    }
}

private fun readSnapshot(resolver: ContentResolver, uri: Uri): String {
    if (uri.scheme != ContentResolver.SCHEME_CONTENT) {
        throw WalletException("Choose a local JSON file in the Android file picker.")
    }

    try {
        if (resolver.getType(uri) !in snapshotTypes) {
            throw WalletException("Choose a JSON or plain text file.")
        }
        val bytes = ByteArray(MAX_SNAPSHOT_BYTES + 1)
        var size = 0
        val stream = resolver.openInputStream(uri)
            ?: throw WalletException(FILE_UNREAD)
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
            throw WalletException("Choose a file of 4,096 bytes or less.")
        }
        return Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes, 0, size)).toString()
    } catch (_: CharacterCodingException) {
        throw WalletException("The selected file must use UTF-8 text.")
    } catch (_: IOException) {
        throw WalletException(FILE_UNREAD)
    } catch (_: SecurityException) {
        throw WalletException("Android did not grant access to the selected file.")
    } catch (_: IllegalArgumentException) {
        throw WalletException("The selected file could not be opened.")
    } catch (_: RuntimeException) {
        // Android passes on what goes wrong in the app that has the file.
        throw WalletException(FILE_UNREAD)
    }
}
