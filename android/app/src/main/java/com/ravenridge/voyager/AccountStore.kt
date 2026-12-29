package com.ravenridge.voyager

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.nio.file.StandardOpenOption

/** One file at a time, in the order the changes were made. */
internal val disk: CoroutineDispatcher = Dispatchers.IO.limitedParallelism(1)

private const val STORE_VERSION = 1
private const val MAX_STORE_BYTES = 512 * 1024
private const val MAX_ADDRESS = 128
private val accountId = Regex("[0-9a-f-]{1,36}")

/**
 * Accounts in a private file on this phone. The file is untrusted input: every address and balance goes back
 * through the Rust checks, and a file that fails them is never changed or replaced on its own.
 */
internal class AccountStore(private val file: File) {
    fun read(): List<Account> = try {
        if (file.exists()) parse(readText()) else emptyList()
    } catch (_: IOException) {
        throw unreadable()
    } catch (_: JSONException) {
        throw unreadable()
    } catch (_: StackOverflowError) {
        // Thousands of brackets in each other are more than Android's JSON reader can follow.
        throw unreadable()
    }

    fun write(accounts: List<Account>) {
        val text = format(accounts)
        // Goes through the same checks as when it is read, so nothing is saved that they would refuse later.
        if (runCatching { parse(text) }.getOrNull() != accounts) throw WalletException("This account or balance isn’t valid.")
        val temporary = File(file.path + ".new")
        try {
            FileOutputStream(temporary).use { output ->
                output.write(text.toByteArray())
                output.channel.force(true)
            }
            Files.move(temporary.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE)
            syncFolder()
        } catch (_: IOException) {
            temporary.delete()
            throw WalletException("Voyager couldn’t save this, so nothing was changed. Check the free space on your phone and try again.")
        }
    }

    fun forget() {
        try {
            Files.deleteIfExists(File(file.path + ".new").toPath())
            Files.deleteIfExists(file.toPath())
            syncFolder()
        } catch (_: IOException) {
            throw WalletException("Voyager couldn’t delete your accounts. Try again, or clear the app’s storage in Android settings.")
        }
    }

    /** Without this, a power cut could bring back what was just replaced or deleted. */
    private fun syncFolder() = try {
        FileChannel.open(file.toPath().parent, StandardOpenOption.READ).use { it.force(true) }
    } catch (_: IOException) {
        // Not every file system can do that. The change itself has worked.
    }

    private fun readText(): String {
        if (file.length() > MAX_STORE_BYTES) throw IOException("Too large")
        return Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(file.readBytes())).toString()
    }

    private fun unreadable() = WalletException("Voyager can’t read your saved accounts.")
}

private fun format(accounts: List<Account>): String {
    val items = accounts.map { account ->
        JSONObject().put("id", account.id).put("name", account.name).put("network", account.network.id)
            .put("address", account.address).put("balance", account.snapshot?.toJson())
    }
    return JSONObject().put("version", STORE_VERSION).put("accounts", JSONArray(items)).toString()
}

private fun parse(text: String): List<Account> {
    val document = JSONObject(text)
    require(document.getInt("version") == STORE_VERSION)
    val items = document.getJSONArray("accounts")
    require(items.length() <= MAX_ACCOUNTS)
    val accounts = List(items.length()) { parseAccount(items.getJSONObject(it)) }
    require(accounts.distinctBy { it.id }.size == accounts.size)
    return accounts
}

private fun parseAccount(item: JSONObject): Account {
    val network = Network.of(item.getString("network"))
    val name = item.getString("name")
    require(name.isNotBlank() && name.length <= MAX_NAME && name.none(Char::isISOControl))
    val account = Account(
        id = item.getString("id"),
        // Older versions kept characters nobody can see. They are no reason to refuse all accounts.
        name = legible(name).trim().ifEmpty { network.title },
        network = network,
        address = if (item.has("address")) item.getString("address") else null,
        snapshot = if (item.has("balance")) checkedSnapshot(item.getJSONObject("balance").toString()) else null,
    )
    require(accountId.matches(account.id))
    val address = account.address
    require(address == null || (address.length <= MAX_ADDRESS && NativeWallet.normalizeAddress(network.id, address) == address))
    require(account.snapshot == null || account.snapshot.network == network)
    return account
}

private fun require(valid: Boolean) {
    if (!valid) throw JSONException("Invalid account file")
}
