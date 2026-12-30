package com.ravenridge.voyager

import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.dialog
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

private val dimming = Color(0x6B070D28)

/**
 * The ground of a sheet. It stays when another sheet or a message takes the place of the one on it.
 * The one for balance files [moves], all others fade at their place.
 */
@Stable
internal class Surface(motion: Motion, val moves: Boolean, there: Boolean = false) {
    /** How much of it can be seen, and for one that fades how far a finger has pulled it down in heights. */
    val shown = Clock(motion, if (there) 1f else 0f, apart = true)
    val pulled = Clock(motion, 0f, apart = true)

    /**
     * The top edge of one that moves goes from one height to the next. Turned around, it first goes on a little, which is before the start
     * of the new way.
     */
    private val grown = Clock(motion, 1f, apart = true, free = true)
    private var before = 0f
    private var full = 0f
    private var another = false
    val height get() = mix(before, full, grown.at)
    val goes get() = if (moves) Timing.FILE_GOES else Timing.SHEET_GOES

    /** [speed] is that of the finger that let it go, in heights per millisecond upward. [another] says that something else is on it now. */
    fun open(speed: Float = 0f, another: Boolean = false) {
        if (another) this.another = true
        shown.turn(1f, if (moves) Timing.FILE else Timing.SHEET, if (moves && speed != 0f) speed else shown.speed)
        pulled.turn(0f, Timing.SHEET_RETURNS)
    }

    fun close(speed: Float = 0f, done: () -> Unit) = shown.turn(0f, goes, if (moves && speed != 0f) speed else shown.speed, done = done)

    /** What is on it is laid out and this high. Only another content makes the edge move, a turned phone doesn't. */
    fun resize(to: Float) {
        val from = height
        val speed = grown.speed * (full - before)
        before = from
        full = to
        grown.hold(1f)
        if (moves && another && from > 0f && from != to) {
            grown.hold(0f)
            grown.turn(1f, Timing.FILE_STEP, speed / (to - from))
        }
        another = false
    }

    fun touch() = grown.hold(grown.at)

    fun pull(way: Float) {
        if (moves) shown.hold((shown.at - way / height).coerceIn(0f, 1f)) else pulled.hold((pulled.at + way / height).coerceIn(0f, 1f))
    }

    /** Lets it go at a [speed] in pixels per millisecond downward. Whether it is far enough down to close. */
    fun far(speed: Float) = (if (moves) 1 - shown.at else pulled.at) + speed / height * Timing.AHEAD > Timing.FAR

    fun letGo() = grown.turn(1f, Timing.FILE_STEP)
}

/**
 * A sheet over the lower part of the page. The page behind it must be hidden from screen readers while it is open.
 * A finger can pull it down. Material's sheet always slides, and opens a window of its own.
 */
@Composable
internal fun BottomSheet(
    model: WalletModel, panel: Panel, title: String, onBack: (() -> Unit)? = null, spoken: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = LocalPalette.current
    val focus = remember { FocusRequester() }
    val head = remember { FocusRequester() }
    val open = panel === model.panel
    if (open) LaunchedEffect(Unit) { focus.requestFocus() }
    // While it goes, the page behind it can already be used.
    val beside = if (open) Modifier.pointerInput(Unit) { detectTapGestures { model.close() } } else Modifier
    Box(Modifier.fillMaxSize().drawBehind { drawRect(dimming, alpha = panel.surface.shown.at) }.then(beside))
    Column(Modifier.fillMaxSize(), Arrangement.Bottom, Alignment.CenterHorizontally) {
        Spacer(Modifier.weight(0.12f))
        Column(
            Modifier.weight(0.88f, fill = false).widthIn(max = 640.dp).fillMaxWidth()
                .onSizeChanged { panel.surface.resize(it.height.toFloat()) }
                .on(panel.surface, colors.sheet)
                .inert(!open)
                .background(colors.sheet, RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                .pointerInput(Unit) { detectTapGestures { } }
                .semantics {
                    paneTitle = spoken ?: title
                    isTraversalGroup = true
                    dialog()
                    dismiss { model.close(); true }
                }
                // A keyboard stays inside until the sheet is closed. After the last thing comes the first one again.
                .focusRequester(focus).focusProperties {
                    onExit = {
                        if (open && requestedFocusDirection == FocusDirection.Next) head.requestFocus() else if (open) cancelFocusChange()
                    }
                }.focusGroup()
                .navigationBarsPadding().padding(start = gutter, end = gutter, bottom = 16.dp),
        ) {
            Column(Modifier.pullable(model, panel)) {
                val handle = Modifier.align(Alignment.CenterHorizontally).padding(top = 9.dp, bottom = 5.dp).size(38.dp, 4.dp)
                Spacer(handle.background(colors.edge, RoundedCornerShape(2.dp)))
                Row(
                    Modifier.focusRequester(head).focusGroup().heightIn(min = 52.dp),
                    Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
                ) {
                    if (onBack != null) Box(Modifier.offset(x = (-14).dp)) { IconButton(Icons.back, "Back", onBack, colors.quiet) }
                    Heading(title, Modifier.weight(1f).offset(x = if (onBack != null) (-14).dp else 0.dp).spoken(spoken), Type.sheet)
                    IconButton(Icons.close, "Close", model::close, colors.quiet)
                }
            }
            Column(Modifier.verticalScroll(rememberScrollState()).padding(2.dp), content = content)
        }
    }
}

/**
 * Draws a sheet where its [surface] is. It is laid out at its final place and only drawn further down. If it really moved, a finger on it
 * would seem to move less than it does.
 */
private fun Modifier.on(surface: Surface, ground: Color) =
    if (!surface.moves) shifted { surface.pulled.at * size.height }.graphicsLayer { alpha = surface.shown.at }
    else drawWithContent {
        val top = size.height - surface.height * surface.shown.at
        // As long as it is higher than what is on it, its ground goes on below.
        if (top < 0) drawRect(ground, Offset(0f, size.height + top - 1), Size(size.width, 1 - top))
        translate(top = top) { this@drawWithContent.drawContent() }
    }.graphicsLayer()

/**
 * Handle and heading follow a finger. Let go far enough down, or fast enough, the sheet closes from where it is. Otherwise it
 * returns to its place. A sheet can also be closed in another way while a finger is on it. From then on the finger has no say,
 * or it would hold the sheet on its way out.
 */
@Composable
private fun Modifier.pullable(model: WalletModel, panel: Panel): Modifier {
    val surface = panel.surface
    val held = { panel === model.panel }
    return draggable(
        rememberDraggableState { way -> if (held()) surface.pull(way) }, Orientation.Vertical,
        onDragStarted = { if (held()) surface.touch() },
        onDragStopped = { velocity ->
            val speed = velocity / 1000
            if (held()) {
                surface.letGo()
                if (surface.far(speed)) model.close(-speed / surface.height) else surface.open(-speed / surface.height)
            }
        },
    )
}
