package com.ravenridge.voyager

import android.content.ContentResolver
import android.net.Uri
import android.os.Bundle
import androidx.compose.foundation.ScrollState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Rect
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.util.UUID

/** The pages. Those of the sample wallet show made-up accounts and never touch real ones. */
internal enum class Screen(val title: String, val sample: Boolean = false) {
    HOME("My accounts"),
    ACCOUNT("Account"),
    ADD("Add account"),
    SAMPLE("Sample wallet", sample = true),
    SAMPLE_ACCOUNT("Sample account", sample = true),
    SEND("Send", sample = true),
    REVIEW("Review", sample = true),
    ;

    val account get() = this == ACCOUNT || this == SAMPLE_ACCOUNT

    /** Not one of the two home pages. */
    val inner get() = this != HOME && this != SAMPLE
}

/**
 * What can lie over the lower part of a page. Those about a balance file come up from below.
 * The last one is only a message and is not kept.
 */
internal enum class Sheet(val moves: Boolean = false) {
    FILTER, SWITCH, RECEIVE, QR, RENAME, REMOVE, FORGET, FILE(moves = true), OLDER(moves = true), REVEAL, FROM, COIN, PROBLEM,
    WALLETS, NEW_WALLET, WALLET_SETTINGS, RENAME_WALLET, REMOVE_WALLET,
}

/** Fields: the account a page or a sheet is about, and the balance file a sheet is about. */
internal const val ID = "id"
internal const val FILE = "file"

/** What is typed and chosen on a page or a sheet. It all goes when that is left. */
internal open class Fields(fields: Map<String, String>) {
    private val fields = mutableStateMapOf<String, String>().apply { putAll(fields) }

    operator fun get(field: String): String = fields[field].orEmpty()
    operator fun set(field: String, value: String) {
        if (value.isEmpty()) fields.remove(field) else fields[field] = value
    }

    fun clear() = fields.clear()
    fun texts() = Bundle().apply { for ((field, value) in fields) putString(field, value) }
}

/** The wallet never has more pages open, more fields on a page or a longer text in one. What is restored is not trusted to keep to that. */
private const val MAX_PAGES = 8
private const val MAX_FIELDS = 64
private const val MAX_TEXT = 4096

private fun texts(saved: Bundle?): Map<String, String> =
    saved?.keySet().orEmpty().take(MAX_FIELDS).associateWith { saved?.getString(it).orEmpty() }.filterValues { it.length <= MAX_TEXT }

/** One page on the back stack. */
internal class Page(val screen: Screen, fields: Map<String, String> = emptyMap(), scroll: Int = 0) : Fields(fields) {
    val scroll = ScrollState(scroll)

    /** How wide the band is and how high, in pixels. */
    var wide = 0
    var band = 0

    /** Where the band ends in the window. How far above that it would be doesn't matter. */
    val edge get() = maxOf(0, band - scroll.value).toFloat()

    /** The planet on the band, and the words that can be in its way when it moves. */
    var globe: Globe? = null
    val words = mutableMapOf<String, Rect>()

    /** The change of the page this one is part of, as long as it lasts. */
    var travel by mutableStateOf<Travel?>(null)

    private var slip by mutableStateOf<Clock?>(null)
    private var before = 0f

    /** How much further the page seems to be scrolled than it is. */
    val slipped get() = slip?.let { (before - scroll.value) * it.at } ?: 0f

    /**
     * Something on it is about to get shorter. If it is scrolled too far for that, it moves to its new place while that closes and doesn't
     * jump there.
     */
    fun slip(motion: Motion, ms: Int) {
        before = scroll.value + slipped
        slip = Clock(motion, 1f).apply { turn(0f, ms) }
    }

    /** Remembers what had the focus. Compose looks only at what is directly inside, so this belongs inside the part that scrolls. */
    val focused = FocusRequester()

    fun save() = Bundle().apply {
        putString(SCREEN, screen.name)
        putInt(SCROLL, scroll.value)
        putBundle(FIELDS, texts())
    }

    companion object {
        private const val SCREEN = "screen"
        private const val SCROLL = "scroll"
        private const val FIELDS = "fields"

        fun restore(saved: Bundle): Page? {
            val screen = Screen.entries.firstOrNull { it.name == saved.getString(SCREEN) } ?: return null
            return Page(screen, texts(saved.getBundle(FIELDS)), maxOf(0, saved.getInt(SCROLL)))
        }
    }
}

/** What lies on a [surface] over [page]: a sheet or a message. */
@Stable
internal class Panel(
    val sheet: Sheet, val page: Page, fields: Map<String, String>, val surface: Surface, val problem: Problem? = null,
) : Fields(fields) {
    /** The account it is about, also if that is gone while the sheet still goes. */
    var account: Account? = null

    /** The sheet that comes back after a message. */
    var below: Panel? = null
}

/** What just happened to an account and can still be seen. The clock runs evenly over the [whole] time in milliseconds. */
internal class Change(val kind: Kind, val account: Account, val who: Identity, val row: Int, motion: Motion, private val whole: Int) {
    enum class Kind { ADDED, REMOVED, FIRST_BALANCE, SWITCHED }

    val clock = Clock(motion, 0f)

    /** Height of its row in pixels. */
    var height = 0f

    /** How much of the part from [start] to [start] + [length] is over. */
    fun part(start: Int, length: Int) = ((clock.at * whole - start) / length).coerceIn(0f, 1f)
}

/** Something that did not work. With [another], another balance file may. */
internal class Problem(val title: String, val text: String, val another: Boolean = false)

/** Accounts, the back stack and the file being opened. It survives rotation, and the back stack also survives process death. */
internal class WalletModel(
    saved: SavedStateHandle,
    private val store: AccountStore,
    private val resolver: ContentResolver,
    val samples: List<Account>,
) : ViewModel() {
    val motion = Motion()
    private val stack = mutableStateListOf<Page>()
    val page get() = stack.last()

    /** Set while one page takes the place of another. */
    var travel by mutableStateOf<Travel?>(null)
        private set

    /** What lies over the page, and the one before it that can still be seen but no longer be used. */
    var panel by mutableStateOf<Panel?>(null)
        private set
    var leaving by mutableStateOf<Panel?>(null)
        private set
    val canGoBack get() = stack.size > 1 || panel != null

    /** `null` until the file has been read. */
    var wallets by mutableStateOf<List<Wallet>?>(null)
        private set
    var activeWalletId by mutableStateOf("")
        private set
    val activeWallet: Wallet?
        get() = wallets?.let { list -> list.firstOrNull { it.id == activeWalletId } ?: list.firstOrNull() }

    /** The accounts of the open wallet, or `null` until the file has been read. */
    val accounts: List<Account>?
        get() = activeWallet?.accounts

    var unreadable by mutableStateOf(false)
        private set

    /** Whether amounts are hidden, in my accounts and in the sample wallet. */
    private var mineHidden by mutableStateOf(false)
    private var sampleHidden by mutableStateOf(false)

    /** What was just changed, as long as that can be seen. */
    var recent by mutableStateOf<Change?>(null)
        private set

    /** Goes up each time an address is copied. */
    var copied by mutableIntStateOf(0)
    var saving by mutableStateOf(false)
        private set
    var opening by mutableStateOf(false)
        private set

    /** The account and wallet a chosen file belongs to. Empty account asks; empty wallet means none is valid. */
    var fileFor by mutableStateOf("")
        private set
    var fileWallet by mutableStateOf("")
        private set

    private val restoredWalletId: String
    private val hadSavedState: Boolean

    init {
        val last = saved.get<Bundle>(STATE)
        hadSavedState = last != null
        val count = (last?.getInt(PAGES) ?: 0).coerceIn(0, MAX_PAGES)
        stack += List(count) { last?.getBundle("$PAGES$it")?.let(Page::restore) }.filterNotNull()
        if (stack.firstOrNull()?.screen != Screen.HOME) stack.add(0, Page(Screen.HOME))
        val sheet = Sheet.entries.firstOrNull { it.name == last?.getString(SHEET) }
        if (sheet != null) panel = Panel(sheet, page, texts(last?.getBundle(SHEET_FIELDS)), Surface(motion, sheet.moves, there = true))
        mineHidden = last?.getBoolean(HIDDEN) == true
        sampleHidden = last?.getBoolean(SAMPLE_HIDDEN) == true
        fileFor = last?.getString(FILE_FOR).orEmpty()
        fileWallet = last?.getString(FILE_WALLET).orEmpty()
        restoredWalletId = last?.getString(WALLET).orEmpty()
        saved.setSavedStateProvider(STATE) {
            Bundle().apply {
                putInt(PAGES, stack.size)
                stack.forEachIndexed { index, page -> putBundle("$PAGES$index", page.save()) }
                (panel?.below ?: panel)?.takeIf { it.problem == null }?.let {
                    putString(SHEET, it.sheet.name)
                    putBundle(SHEET_FIELDS, it.texts())
                }
                putBoolean(HIDDEN, mineHidden)
                putBoolean(SAMPLE_HIDDEN, sampleHidden)
                putString(FILE_FOR, fileFor)
                putString(FILE_WALLET, fileWallet)
                putString(WALLET, activeWalletId)
            }
        }
        load()
    }

    /** The accounts of the wallet this page belongs to. */
    fun accounts(page: Page): List<Account> = if (page.screen.sample) samples else accounts.orEmpty()
    fun account(page: Page, id: String = page[ID]): Account? = accounts(page).firstOrNull { it.id == id }

    private val mine by derivedStateOf { identities(accounts.orEmpty()) }
    private val made = identities(samples)

    /** How this account is told apart from the others in the wallet of this page. */
    fun identity(page: Page, account: Account): Identity =
        (if (page.screen.sample) made else mine)[account.id] ?: identities(listOf(account)).getValue(account.id)

    fun open(screen: Screen, vararg fields: Pair<String, String>) {
        dismiss()
        val from = page
        // Whoever changes their mind again gets the page that is still leaving, with what is on it.
        val leaving = travel?.takeIf { it.first === from }?.second
        val again = leaving?.takeIf { page -> page.screen == screen && fields.all { (field, value) -> page[field] == value } }
        val next = again ?: Page(screen, fields.toMap())
        stack += next
        move(from, next, from)
    }

    /** Closes what lies on top: a message, a sheet, or the page. */
    fun back() {
        when {
            // The codes belong to the list they were chosen from.
            panel?.sheet == Sheet.QR && page[ID].isEmpty() -> show(Sheet.RECEIVE)
            panel?.sheet == Sheet.OLDER -> show(Sheet.FILE, FILE to panel?.get(FILE).orEmpty())
            panel?.sheet == Sheet.NEW_WALLET -> show(Sheet.WALLETS)
            panel?.sheet == Sheet.WALLET_SETTINGS -> show(Sheet.WALLETS)
            panel?.sheet == Sheet.RENAME_WALLET -> show(Sheet.WALLET_SETTINGS)
            panel?.sheet == Sheet.REMOVE_WALLET -> show(Sheet.WALLET_SETTINGS)
            panel != null -> close()
            stack.size > 1 -> {
                val left = stack.removeAt(stack.lastIndex)
                move(page, left, left)
            }
        }
    }

    /** Leaves the fee calculator for the page it was opened from. */
    fun sent() {
        val left = page
        stack.removeAll { it.screen == Screen.SEND || it.screen == Screen.REVIEW }
        move(page, left, left)
    }

    /**
     * Starts the change from one page to another. If these two pages are already changing, somebody has changed their mind, and the
     * movement turns around from where it is. If two other pages are still changing, they first jump to where they were going.
     */
    private fun move(first: Page, second: Page, from: Page) {
        val now = travel?.takeIf { it.first === first && it.second === second } ?: run {
            motion.settle()
            Travel(motion, first, second, from)
        }
        travel = now
        for (page in listOf(first, second)) page.travel = now
        now.turn(if (from === first) second else first) {
            travel = null
            for (page in listOf(first, second)) page.travel = null
        }
    }

    /** Opens a sheet in place of the one that is open or still leaving. */
    fun show(sheet: Sheet, vararg fields: Pair<String, String>) = Panel(sheet, page, fields.toMap(), surface(sheet.moves)).also(::put)

    /** The one that can be seen, unless that moves and the next one fades or the other way round. */
    private fun surface(moves: Boolean) = (panel ?: leaving)?.surface?.takeIf { it.moves == moves } ?: Surface(motion, moves)

    private fun put(next: Panel) {
        if (panel?.surface !== next.surface) dismiss()
        if (leaving?.surface === next.surface) leaving = null
        panel = next
        next.surface.open(another = true)
    }

    /** With [file] it is about a balance file, also if no sheet is open yet. */
    private fun warn(problem: Problem, file: Boolean = false) {
        val below = panel?.takeIf { it.problem == null }
        val surface = surface(moves = file || below?.surface?.moves == true)
        put(Panel(Sheet.PROBLEM, page, emptyMap(), surface, problem).also { it.below = below })
    }

    /** Closes the open sheet. After a message comes the sheet below it again. [speed] is that of a finger, see [Surface.open]. */
    fun close(speed: Float = 0f) {
        val below = panel?.below
        if (below != null) put(below) else dismiss(speed)
    }

    private fun dismiss(speed: Float = 0f) {
        val last = panel ?: return
        panel = null
        leaving = last
        last.surface.close(speed) { if (leaving === last) leaving = null }
    }

    fun hidden(page: Page) = if (page.screen.sample) sampleHidden else mineHidden

    /** Hides or shows the amounts of the wallet this page belongs to. What changes on a page while it moves is at its place at once. */
    fun hide(page: Page, hide: Boolean) {
        motion.settle()
        if (page.screen.sample) sampleHidden = hide else mineHidden = hide
    }

    /** The list of accounts, unfiltered, with one of them open on top. */
    private fun home(open: String? = null, scroll: Int = 0) {
        motion.settle()
        stack.removeRange(1, stack.size)
        stack[0] = Page(Screen.HOME, scroll = scroll)
        if (open != null) stack += Page(Screen.ACCOUNT, mapOf(ID to open))
    }

    fun load() {
        viewModelScope.launch {
            val previousActive = activeWalletId.ifEmpty { if (hadSavedState) restoredWalletId else "" }
            try {
                val book = withContext(disk) { store.read() }
                wallets = book.wallets
                val preferred = activeWalletId.ifEmpty { restoredWalletId }
                activeWalletId = if (preferred.isNotEmpty() && book.wallets.any { it.id == preferred }) preferred else book.activeId
                unreadable = false
            } catch (_: WalletException) {
                wallets = listOf(Wallet(FIRST_WALLET_ID, DEFAULT_WALLET_NAME))
                // Not known yet. If the file can be read later, it says which wallet was open.
                activeWalletId = ""
                unreadable = true
            }
            if (previousActive.isNotEmpty() && previousActive != activeWalletId) {
                clearWalletUi()
            } else if (hadSavedState && previousActive.isEmpty() && wallets.orEmpty().size > 1) {
                clearWalletUi()
            }
            if (fileWallet.isNotEmpty() && fileWallet != activeWalletId) {
                fileFor = ""
                fileWallet = ""
            }
            stack.removeAll { !complete(it) }
            if (panel?.let(::complete) == false) panel = null
        }
    }

    /** Drops pages, filters and sheets belonging to a real wallet that is no longer open. */
    private fun clearWalletUi() {
        val sampleOnly = stack.filter { it.screen.sample }
        val keepingSample = panel?.page?.screen?.sample == true
        stack.clear()
        stack.add(Page(Screen.HOME))
        stack.addAll(sampleOnly)
        if (!keepingSample) panel = null
        fileFor = ""
        fileWallet = ""
    }

    /** A page or a sheet about an account that is gone has nothing to show. After a restart nothing else is taken for granted either. */
    private fun complete(page: Page) = when (page.screen) {
        Screen.HOME, Screen.ADD, Screen.SAMPLE -> true
        Screen.ACCOUNT, Screen.SAMPLE_ACCOUNT -> account(page) != null
        Screen.SEND, Screen.REVIEW -> account(page)?.coins.orEmpty().any { it.coin == page[COIN] }
    }

    private fun complete(panel: Panel) = panel.page in stack && when (panel.sheet) {
        Sheet.FILTER, Sheet.FORGET -> true
        Sheet.WALLETS, Sheet.NEW_WALLET, Sheet.WALLET_SETTINGS, Sheet.RENAME_WALLET -> !panel.page.screen.sample
        Sheet.REMOVE_WALLET -> !panel.page.screen.sample && wallets.orEmpty().size > 1
        Sheet.SWITCH, Sheet.RENAME, Sheet.REMOVE, Sheet.FROM, Sheet.COIN -> account(panel.page) != null
        Sheet.RECEIVE -> accounts(panel.page).any { it.address != null }
        Sheet.QR -> account(panel.page, panel[ID])?.address != null
        Sheet.REVEAL -> panel.page.screen.sample
        Sheet.FILE -> file(panel) != null && (fileFor.isEmpty() || (fileWallet == activeWalletId && account(panel.page, fileFor) != null))
        Sheet.OLDER -> file(panel)?.let { it.network == account(panel.page, panel[ID])?.snapshot?.network } == true
        Sheet.PROBLEM -> panel.problem != null
    }

    private fun file(panel: Panel) = runCatching { checkedSnapshot(panel[FILE]) }.getOrNull()

    /** Applies a change to what is on disk, so nothing is shown that was not saved. */
    private fun change(edit: (WalletBook) -> WalletBook, file: Boolean = false, done: (WalletBook) -> Unit) =
        work("Nothing was changed", file) {
            val book = withContext(disk) { store.change(edit) }
            wallets = book.wallets
            activeWalletId = book.activeId
            motion.settle()
            dismiss()
            done(book)
        }

    private fun work(failure: String, file: Boolean = false, action: suspend () -> Unit) {
        if (saving) return
        saving = true
        viewModelScope.launch {
            try {
                action()
            } catch (reason: WalletException) {
                warn(Problem(failure, reason.message.orEmpty()), file)
            } finally {
                saving = false
            }
        }
    }

    /** Shows what happened, once the sheet is gone. */
    private fun mark(kind: Change.Kind, account: Account, whole: Int, row: Int = 0, who: Identity = identity(page, account)) {
        val now = Change(kind, account, who, row, motion, whole)
        recent = now
        val wait = if (kind == Change.Kind.SWITCHED) 0 else leaving?.surface?.goes ?: 0
        now.clock.turn(1f, whole, wait = wait, even = true) { if (recent === now) recent = null }
    }

    /** Goes straight from one account to another. */
    fun switch(page: Page, to: Account) {
        close()
        motion.settle()
        page[ID] = to.id
        mark(Change.Kind.SWITCHED, to, Timing.NAME)
    }

    fun switchWallet(id: String) {
        if (id == activeWalletId) {
            close()
            return
        }
        change({ book ->
            if (book.wallets.none { it.id == id }) throw WalletException("This wallet is no longer in Voyager.")
            book.copy(activeId = id)
        }) {
            fileFor = ""
            fileWallet = ""
            recent = null
            home()
        }
    }

    fun createWallet(name: String) {
        val trimmed = name.trim()
        change({ book ->
            if (book.wallets.size >= MAX_WALLETS) throw WalletException("Voyager can hold $MAX_WALLETS wallets. Remove one first.")
            val walletName = trimmed.ifEmpty { freeWalletName(book.wallets) }
            val wallet = Wallet(UUID.randomUUID().toString(), walletName, emptyList())
            book.copy(wallets = book.wallets + wallet, activeId = wallet.id)
        }) {
            fileFor = ""
            fileWallet = ""
            recent = null
            home()
        }
    }

    fun renameWallet(id: String, name: String) = change({ book ->
        if (book.wallets.none { it.id == id }) throw WalletException("This wallet is no longer in Voyager.")
        book.replaceWallet(id) { it.copy(name = name) }
    }) {}

    fun removeWallet(id: String) {
        val wasActive = activeWalletId == id
        change({ book ->
            if (book.wallets.size <= 1) throw WalletException("You need at least one wallet.")
            val remaining = book.wallets.filterNot { it.id == id }
            if (remaining.size == book.wallets.size) throw WalletException("This wallet is no longer in Voyager.")
            val nextActive = if (book.activeId == id) remaining.first().id else book.activeId
            book.copy(wallets = remaining, activeId = nextActive)
        }) {
            if (wasActive) {
                fileFor = ""
                fileWallet = ""
                recent = null
                home()
            }
        }
    }

    /** The newest account comes first. */
    fun add(network: Network, address: String?, name: String = "", snapshot: Snapshot? = null) {
        val targetWalletId = activeWalletId
        change({ book ->
            if (book.allAccounts.size >= MAX_ACCOUNTS) throw WalletException("Voyager can hold $MAX_ACCOUNTS accounts. Remove one first.")
            val target = book.wallets.firstOrNull { it.id == targetWalletId }
                ?: throw WalletException("This wallet is no longer in Voyager.")
            val found = address?.let { findTwin(network, it, book.wallets, targetWalletId) }
            if (found != null) throw WalletException(alreadyAdded(found, targetWalletId))
            val account = Account(UUID.randomUUID().toString(), name.ifEmpty { freeName(network, target.accounts) }, network, address, snapshot)
            book.replaceWallet(targetWalletId) { it.copy(accounts = listOf(account) + it.accounts) }
        }) { book ->
            home()
            book.active.accounts.firstOrNull()?.let { mark(Change.Kind.ADDED, it, Timing.MARK) }
        }
    }

    fun rename(id: String, name: String) {
        val targetWalletId = activeWalletId
        change({ book ->
            book.replaceWallet(targetWalletId) { it.copy(accounts = it.accounts.map { account -> if (account.id == id) account.copy(name = name) else account }) }
        }) {}
    }

    fun remove(id: String) {
        val targetWalletId = activeWalletId
        val row = accounts.orEmpty().indexOfFirst { it.id == id }
        val account = accounts?.getOrNull(row) ?: return
        val who = identity(page, account)
        change({ book ->
            book.replaceWallet(targetWalletId) { it.copy(accounts = it.accounts.filterNot { item -> item.id == id }) }
        }) {
            home(scroll = stack[0].scroll.value)
            // Only its name and planet are still seen.
            val rest = account.copy(address = null, snapshot = account.snapshot?.copy(balances = emptyList()))
            mark(Change.Kind.REMOVED, rest, Timing.ROW_LEAVES + Timing.GAP, row, who)
        }
    }

    /** A file that may be older than the balance the account has only takes its place if somebody wants it [anyway]. */
    fun attach(id: String, snapshot: Snapshot, anyway: Boolean = false) {
        val targetWalletId = activeWalletId
        val now = accounts?.firstOrNull { it.id == id }
        val last = now?.snapshot
        if (!anyway && last != null && last.network == snapshot.network && snapshot.doubtfulAfter(last)) {
            show(Sheet.OLDER, ID to id, FILE to snapshot.toJson().toString())
            return
        }
        val first = now?.takeIf { last == null }
        change({ book ->
            val wallet = book.wallets.firstOrNull { it.id == targetWalletId }
                ?: throw WalletException("This wallet is no longer in Voyager.")
            val account = wallet.accounts.firstOrNull { it.id == id }
                ?: throw WalletException("This account is no longer in this wallet.")
            snapshot.mustFit(account)
            book.replaceWallet(targetWalletId) { it.copy(accounts = it.accounts.map { item -> if (item.id == id) item.copy(snapshot = snapshot) else item }) }
        }, file = true) {
            if (page[ID] != id) home(open = id)
            if (first != null) mark(Change.Kind.FIRST_BALANCE, first, Timing.ENGRAVE)
        }
    }

    fun forgetEverything() = work("Couldn’t finish deleting saved accounts") {
        val keyRemoved = withContext(disk) { store.forget() }
        wallets = listOf(Wallet(FIRST_WALLET_ID, DEFAULT_WALLET_NAME))
        activeWalletId = FIRST_WALLET_ID
        unreadable = false
        fileFor = ""
        fileWallet = ""
        recent = null
        dismiss()
        home()
        if (!keyRemoved) {
            show(Sheet.FORGET)
            warn(Problem(
                "Saved accounts deleted",
                "Voyager couldn’t remove the encryption key. Close this message and try again, or clear the app’s storage in Android settings.",
            ))
        }
    }

    /** A message that another file may help stays open behind the system's file picker. */
    fun chooseFile(id: String) {
        fileFor = id
        fileWallet = activeWalletId
        opening = true
    }

    fun pickerFailed(text: String) {
        opening = false
        warn(Problem("Cannot open a file", text), file = true)
    }

    fun fileChosen(uri: Uri?) {
        if (uri == null) {
            opening = false
            return
        }
        val targetWalletId = fileWallet
        val targetAccountId = fileFor
        opening = true
        viewModelScope.launch {
            try {
                // The app that has the file may never answer, and nothing ends that wait. What it says later is ignored.
                val file = viewModelScope.async(Dispatchers.IO) { importSnapshot(resolver, uri) }
                val snapshot = withTimeoutOrNull(FILE_LIMIT) { file.await() } ?: throw WalletException(FILE_UNREAD)
                if (targetWalletId.isEmpty() || targetWalletId != activeWalletId) {
                    throw WalletException("The open wallet changed while this file was selected. Open it again for the wallet you want.")
                }
                if (targetAccountId.isNotEmpty()) {
                    val target = accounts?.firstOrNull { it.id == targetAccountId }
                        ?: throw WalletException("This account is no longer in this wallet.")
                    snapshot.mustFit(target)
                }
                show(Sheet.FILE, FILE to snapshot.toJson().toString())
            } catch (reason: WalletException) {
                val another = targetWalletId.isNotEmpty() && targetWalletId == activeWalletId
                warn(Problem("Cannot open this file", reason.message.orEmpty(), another = another), file = true)
            } finally {
                opening = false
            }
        }
    }

    private companion object {
        const val STATE = "wallet"
        const val PAGES = "pages"
        const val SHEET = "sheet"
        const val SHEET_FIELDS = "sheet fields"
        const val HIDDEN = "hidden"
        const val SAMPLE_HIDDEN = "sample hidden"
        const val FILE_FOR = "file"
        const val FILE_WALLET = "file wallet"
        const val WALLET = "active wallet"
    }
}

private fun Snapshot.mustFit(account: Account) {
    if (account.network != network) throw WalletException("This file is for ${network.title}, but ${account.name} is on ${account.network.title}.")
}

internal data class FoundAccount(val wallet: Wallet, val account: Account)

internal fun twin(network: Network, address: String, accounts: List<Account>): Account? =
    accounts.firstOrNull { it.network == network && it.address != null && sameAddress(network, it.address, address) }

internal fun findTwin(network: Network, address: String, wallets: List<Wallet>, activeWalletId: String): FoundAccount? {
    val ordered = wallets.sortedBy { if (it.id == activeWalletId) 0 else 1 }
    for (wallet in ordered) {
        val match = twin(network, address, wallet.accounts)
        if (match != null) return FoundAccount(wallet, match)
    }
    return null
}

internal fun alreadyAdded(twin: Account) = "You already added this account as ${twin.name}."

internal fun alreadyAdded(found: FoundAccount, activeWalletId: String) =
    if (found.wallet.id == activeWalletId) alreadyAdded(found.account)
    else "You already added this account as ${found.account.name} in the wallet ${found.wallet.name}."
