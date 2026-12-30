package com.ravenridge.voyager

import android.content.ActivityNotFoundException
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.lifecycle.compose.LifecycleStartEffect
import kotlinx.coroutines.delay

@Composable
internal fun WalletApp(model: WalletModel) {
    val picker = rememberLauncherForActivityResult(remember { OpenLocalSnapshot() }, model::fileChosen)
    val openFile = { account: String ->
        model.chooseFile(account)
        try {
            picker.launch(snapshotTypes)
        } catch (_: ActivityNotFoundException) {
            model.pickerFailed("The Android file picker is unavailable.")
        } catch (_: SecurityException) {
            model.pickerFailed("The Android file picker could not be opened.")
        }
    }
    BackHandler(model.canGoBack, model::back)
    LaunchedEffect(model) { model.motion.run() }
    LifecycleStartEffect(model) {
        model.motion.hidden = false
        onStopOrDispose { model.motion.hidden = true }
    }
    Box(Modifier.fillMaxSize().onSizeChanged { model.motion.settle(all = true) }.stage(model)) {
        val travel = model.travel
        // Gets the focus from a page that leaves and can't be seen. So the next key finds the first control of the new page.
        val nowhere = remember { FocusRequester() }
        Nowhere(nowhere) { model.travel != null }
        for (page in if (travel == null) listOf(model.page) else listOf(travel.first, travel.second)) key(page) {
            val live = page === model.page
            val covered = live && model.panel != null
            // Somebody who closes a sheet is back at what opened it. Before the accounts are read, there is no page yet.
            if (live && model.accounts != null) LaunchedEffect(covered) {
                if (covered) page.focused.saveFocusedChild() else page.focused.restoreFocusedChild()
            }
            val silent = if (covered) Modifier.clearAndSetSemantics {} else Modifier
            Box(Modifier.zIndex(if (live) 1f else 0f).inert(!live, nowhere).then(silent).imePadding()) {
                ShownPage(model, page, openFile)
            }
        }
        // A sheet that was open before a restart is only shown if the accounts still fit it.
        if (model.accounts != null) for (panel in listOfNotNull(model.leaving, model.panel)) key(panel) {
            val leaving = if (panel === model.leaving) Modifier.outOfReach() else Modifier
            Box(Modifier.zIndex(2f).then(leaving).imePadding()) { PanelSheet(model, panel, openFile) }
        }
        Copied(model, Modifier.zIndex(3f).align(Alignment.BottomCenter).imePadding())
    }
}

/** Draws any page, also one that is not on top of the stack. */
@Composable
private fun ShownPage(model: WalletModel, page: Page, openFile: (String) -> Unit) {
    // Nothing is known until the file has been read.
    if (model.accounts == null) return
    val account = model.account(page)
    when (page.screen) {
        Screen.HOME, Screen.SAMPLE -> Home(model, page, openFile)
        Screen.ADD -> AddAccount(model, page)
        Screen.ACCOUNT, Screen.SAMPLE_ACCOUNT -> if (account != null) AccountPage(model, page, account, openFile)
        Screen.SEND -> if (account != null) Send(model, page, account)
        Screen.REVIEW -> if (account != null) Review(model, page, account)
    }
}

@Composable
private fun Copied(model: WalletModel, modifier: Modifier) {
    LaunchedEffect(model.copied) {
        if (model.copied > 0) {
            delay(Timing.COPIED)
            model.copied = 0
        }
    }
    if (model.copied > 0) Text(
        "Address copied",
        modifier.navigationBarsPadding().padding(bottom = 78.dp).background(LocalPalette.current.ink, rounded)
            .padding(horizontal = 16.dp, vertical = 10.dp).semantics { liveRegion = LiveRegionMode.Polite },
        color = LocalPalette.current.page,
    )
}
