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

private const val STORE_VERSION = 2
private const val LEGACY_VERSION = 1
private const val MAX_STORE_BYTES = 512 * 1024
private const val MAX_ADDRESS = 128
private val accountId = Regex("[0-9a-f-]{1,36}")

/**
 * Wallets and accounts in a private file on this phone. The file is untrusted input: every address and balance goes back
 * through the Rust checks, and a file that fails them is never changed or replaced on its own.
 */
internal class AccountStore(private val legacy: File, keys: AccountKeys) {
    private val protection = AccountProtection(keys)
    private val file = File(legacy.parentFile, "accounts.v2")

    fun read(): WalletBook {
        val loaded = loadSaved()
        val numbered = loaded.saved.numbered()
        if (loaded.version != STORE_VERSION || numbered != loaded.saved || (legacy.exists() && !file.exists())) {
            write(numbered)
        }
        return numbered.toBook()
    }

    /** Applies a change to what is on disk and returns what was saved. */
    fun change(edit: (WalletBook) -> WalletBook): WalletBook {
        val saved = loadSaved().saved.numbered()
        val edited = edit(saved.toBook())
        return saved.copy(wallets = edited.wallets, activeId = edited.activeId).numbered().also(::write).toBook()
    }

    private fun loadSaved(): Loaded = try {
        when {
            file.exists() -> {
                // Never fall back to plaintext after an authentication error.
                val data = readBounded(file, MAX_STORE_BYTES + protection.overhead)
                val loaded = parse(decode(protection.open(data)))
                removeLegacy()
                loaded
            }
            legacy.exists() -> parse(decode(readBounded(legacy, MAX_STORE_BYTES)))
            else -> Loaded(Saved(listOf(Wallet(FIRST_WALLET_ID, DEFAULT_WALLET_NAME)), FIRST_WALLET_ID, 0), STORE_VERSION)
        }
    } catch (_: IOException) {
        throw unreadable()
    } catch (_: JSONException) {
        throw unreadable()
    } catch (_: StackOverflowError) {
        // Thousands of brackets in each other are more than Android's JSON reader can follow.
        throw unreadable()
    }

    private fun write(saved: Saved) {
        val text = format(saved)
        // Goes through the same checks as when it is read, so nothing is saved that they would refuse later.
        if (runCatching { parse(text).saved }.getOrNull() != saved) throw WalletException("This account or balance isn’t valid.")
        val temporary = File(file.path + ".new")
        try {
            val plain = text.toByteArray()
            if (plain.size > MAX_STORE_BYTES) throw IOException("Account file too large")
            val encrypted = protection.seal(plain)
            if (!protection.open(encrypted).contentEquals(plain)) throw IOException("Account file verification failed")
            FileOutputStream(temporary).use { output ->
                output.write(encrypted)
                output.channel.force(true)
            }
            Files.move(temporary.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE)
            syncFolder()
            removeLegacy()
        } catch (_: IOException) {
            temporary.delete()
            throw WalletException("Voyager couldn’t finish protecting your accounts. Reopen the app to check the saved state.")
        }
    }

    private fun removeLegacy() {
        Files.deleteIfExists(File(legacy.path + ".new").toPath())
        Files.deleteIfExists(legacy.toPath())
    }

    /** Returns whether the encryption key was also removed after deleting the account files. */
    fun forget(): Boolean {
        try {
            Files.deleteIfExists(File(file.path + ".new").toPath())
            removeLegacy()
            Files.deleteIfExists(file.toPath())
            syncFolder()
        } catch (_: IOException) {
            throw WalletException("Voyager couldn’t finish deleting your accounts. Try again, or clear the app’s storage in Android settings.")
        }
        return try {
            protection.forget()
            true
        } catch (_: IOException) {
            false
        }
    }

    /** Without this, a power cut could bring back what was just replaced or deleted. */
    private fun syncFolder() = try {
        FileChannel.open(file.toPath().parent, StandardOpenOption.READ).use { it.force(true) }
    } catch (_: IOException) {
        // Not every file system can do that. The change itself has worked.
    }

    private fun readBounded(source: File, limit: Int): ByteArray {
        FileChannel.open(source.toPath(), StandardOpenOption.READ).use { channel ->
            val size = channel.size()
            if (size > limit) throw IOException("Too large")
            val buffer = ByteBuffer.allocate(size.toInt())
            while (buffer.hasRemaining()) if (channel.read(buffer) <= 0) throw IOException("Incomplete file")
            if (channel.size() != size) throw IOException("File changed")
            return buffer.array()
        }
    }

    private fun decode(data: ByteArray) = Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(data)).toString()

    private fun unreadable() = WalletException("Voyager can’t read your saved accounts.")
}

/** What the file holds. [last] is the highest number an account ever had, so that none is given twice, also after a removal. */
private data class Saved(val wallets: List<Wallet>, val activeId: String, val last: Int) {
    /** Gives accounts without a number the next ones, in their order. */
    fun numbered(): Saved {
        var next = last
        val all = wallets.map { wallet ->
            wallet.copy(accounts = wallet.accounts.map { if (it.number > 0) it else it.copy(number = ++next) })
        }
        return copy(wallets = all, last = next)
    }

    fun toBook() = WalletBook(wallets, activeId)
}

private data class Loaded(val saved: Saved, val version: Int)

private fun format(saved: Saved): String {
    val wallets = saved.wallets.map { wallet ->
        val items = wallet.accounts.map { account ->
            JSONObject().put("id", account.id).put("number", account.number).put("name", account.name).put("network", account.network.id)
                .put("address", account.address).put("balance", account.snapshot?.toJson())
        }
        JSONObject().put("id", wallet.id).put("name", wallet.name).put("accounts", JSONArray(items))
    }
    return JSONObject()
        .put("version", STORE_VERSION)
        .put("last_number", saved.last)
        .put("active_wallet", saved.activeId)
        .put("wallets", JSONArray(wallets))
        .toString()
}

private fun parse(text: String): Loaded {
    val document = JSONObject(text)
    val version = document.get("version") as? Int ?: throw JSONException("Invalid account file")
    return when (version) {
        LEGACY_VERSION -> Loaded(parseLegacy(document), LEGACY_VERSION)
        STORE_VERSION -> Loaded(parseV2(document), STORE_VERSION)
        else -> throw JSONException("Unknown account file version")
    }
}

private fun parseLegacy(document: JSONObject): Saved {
    val items = document.getJSONArray("accounts")
    require(items.length() <= MAX_ACCOUNTS)
    val accounts = List(items.length()) { parseAccount(items.getJSONObject(it)) }
    val last = checkAccountsAndLast(accounts, document, requireLast = false)
    return Saved(listOf(Wallet(FIRST_WALLET_ID, DEFAULT_WALLET_NAME, accounts)), FIRST_WALLET_ID, last)
}

private fun parseV2(document: JSONObject): Saved {
    val items = document.getJSONArray("wallets")
    require(items.length() in 1..MAX_WALLETS)
    val wallets = List(items.length()) { parseWallet(items.getJSONObject(it)) }
    require(wallets.distinctBy { it.id }.size == wallets.size)
    val accounts = wallets.flatMap { it.accounts }
    require(accounts.size <= MAX_ACCOUNTS)
    val last = checkAccountsAndLast(accounts, document, requireLast = true)
    val activeId = document.get("active_wallet") as? String ?: throw JSONException("Invalid account file")
    require(wallets.any { it.id == activeId })
    return Saved(wallets, activeId, last)
}

private fun checkAccountsAndLast(accounts: List<Account>, document: JSONObject, requireLast: Boolean): Int {
    require(accounts.distinctBy { it.id }.size == accounts.size)
    val numbers = accounts.map { it.number }.filter { it > 0 }
    require(numbers.distinct().size == numbers.size)
    val highest = numbers.maxOrNull() ?: 0
    val last = when {
        document.has("last_number") -> document.get("last_number") as? Int ?: throw JSONException("Invalid account file")
        requireLast -> throw JSONException("Invalid account file")
        else -> highest
    }
    require(last >= highest)
    return last
}

private fun parseWallet(item: JSONObject): Wallet {
    val id = item.get("id") as? String ?: throw JSONException("Invalid account file")
    require(accountId.matches(id))
    val rawName = item.get("name") as? String ?: throw JSONException("Invalid account file")
    require(rawName.isNotBlank() && rawName.length <= MAX_NAME && rawName.none(Char::isISOControl))
    val name = legible(rawName).trim()
    require(name.isNotEmpty())
    val items = item.getJSONArray("accounts")
    require(items.length() <= MAX_ACCOUNTS)
    val accounts = List(items.length()) { parseAccount(items.getJSONObject(it)) }
    return Wallet(id, name, accounts)
}

/** A whole number above zero. Android's own function also takes texts and cuts off fractions. */
private fun JSONObject.getNumber(name: String): Int = (get(name) as? Int ?: 0).also { require(it > 0) }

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
        number = if (item.has("number")) item.getNumber("number") else 0,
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
