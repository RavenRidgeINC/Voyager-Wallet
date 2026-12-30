package com.ravenridge.voyager

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusTarget
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.currentCoroutineContext
import kotlin.math.abs

/** How long things take in milliseconds, and how far they go. */
internal object Timing {
    /** A change of the page, and one to the page of an account. [START] is the speed it starts at, in whole ways for that time. */
    const val PAGE = 400
    const val OPEN = 420
    const val START = 1.65f

    const val TABS = 420
    const val COIN = 320
    const val ENGRAVE = 520

    /** The name of an account somebody switched to is uncovered on its way up. */
    const val NAME = 280

    /** A removed row leaves to the left, and the next ones close the gap. A new row pushes them down and stays marked for a while. */
    const val ROW_LEAVES = 220
    const val GAP = 360
    const val MARK = 1300
    val nudge = 12.dp
    val away = 16.dp

    /** A sheet appears and goes. Pulled down, it returns to its place. */
    const val SHEET = 180
    const val SHEET_GOES = 160
    const val SHEET_RETURNS = 220

    /** The one for balance files comes up from below, goes down again, and gets higher or lower from one step to the next. */
    const val FILE = 340
    const val FILE_GOES = 280
    const val FILE_STEP = 280

    /** A sheet that is let go closes if it would be this far down, in heights, after this long at the same speed. */
    const val FAR = 0.42f
    const val AHEAD = 200

    const val PRESS = 120
    const val COPIED = 1500L

    /** The soft curves of what can't be turned around. */
    val both = CubicBezierEasing(0.42f, 0f, 0.58f, 1f)
    val out = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)
}

internal fun mix(from: Float, to: Float, share: Float) = from + (to - from) * share

/**
 * One movement as a number from 0 to 1. It changes with every frame, so only code that draws may read it. Read in a composable or for a
 * layout, it would make all of that run again for every frame.
 *
 * [Motion.settle] ends the movements on a page at once when something else on it changes. Those that are [apart], which sheets are, go on.
 * A movement that is turned around first goes on a little in its old direction. It stops at 0 or 1 then, unless it is [free] to go past.
 */
@Stable
internal class Clock(private val motion: Motion, at: Float, val apart: Boolean = false, private val free: Boolean = false) {
    var at by mutableFloatStateOf(at)
        private set
    var moving by mutableStateOf(false)

    /** Where it is heading. What is laid out is already there. */
    var goal by mutableFloatStateOf(at)
        private set

    /** Per millisecond. */
    var speed = 0f
        private set
    private var start = at
    private var push = 0f
    private var span = 1f
    private var time = 0f
    private var even = false
    private var done = {}

    /**
     * Heads for [goal] from where it is, at the speed it has. So it can turn around at any moment without a jump.
     * A shorter way takes less time.
     * [even] is for what doesn't move and only becomes more or less.
     */
    fun turn(goal: Float, ms: Int, speed: Float = this.speed, wait: Int = 0, even: Boolean = false, done: () -> Unit = {}) {
        this.goal = goal
        this.even = even
        this.done = done
        start = at
        push = speed
        span = ms * (0.6f + 0.4f * abs(goal - start))
        time = -wait.toFloat()
        // Nothing to do, so no frames either.
        if (start == goal && push == 0f) settle() else motion.start(this)
    }

    /** A cubic Hermite curve that starts with the speed of before and ends with none. */
    fun step(ms: Float) {
        time += ms
        if (time >= span) return settle()
        val u = maxOf(0f, time) / span
        val way = goal - start
        val to = if (even) start + way * u else start + way * u * u * (3 - 2 * u) + push * span * u * (1 - u) * (1 - u)
        at = if (free) to else to.coerceIn(0f, 1f)
        speed = if (even) 0f else 6 * way * u * (1 - u) / span + push * (1 - u) * (1 - 3 * u)
    }

    /** Follows a finger. */
    fun hold(at: Float) {
        motion.stop(this)
        this.at = at
        speed = 0f
    }

    fun settle() {
        hold(goal)
        val last = done
        done = {}
        last()
    }
}

/** Runs the clocks, and asks for frames only while one of them moves. */
@Stable
internal class Motion {
    private val running = mutableListOf<Clock>()
    private val wake = Channel<Unit>(Channel.CONFLATED)
    private var scale: MotionDurationScale? = null

    /** Nobody sees the app. */
    var hidden = false
        set(value) {
            field = value
            if (value) settle(all = true)
        }

    /** The system's animation scale. 0 means that nothing may move, which is also what "Remove animations" sets. */
    private val factor get() = scale?.scaleFactor ?: 1f

    fun start(clock: Clock) {
        if (clock !in running) running += clock
        clock.moving = true
        if (hidden || factor == 0f) clock.settle() else wake.trySend(Unit)
    }

    fun stop(clock: Clock) {
        running -= clock
        clock.moving = false
    }

    /** Everything on the page is at its place at once. */
    fun settle(all: Boolean = false) {
        for (clock in running.toList()) if (all || !clock.apart) clock.settle()
    }

    suspend fun run() {
        scale = currentCoroutineContext()[MotionDurationScale]
        while (true) {
            wake.receive()
            var last = 0L
            while (running.isNotEmpty()) withFrameNanos { now ->
                // The frame that builds a new page takes longer. What moves must not skip that time.
                val ms = if (last == 0L) 0f else minOf((now - last) / 1_000_000f, 34f)
                last = now
                if (factor == 0f) settle(all = true)
                for (clock in running.toList()) if (clock.moving) clock.step(ms / factor)
            }
        }
    }
}

/**
 * Draws something further down than it is, or further up. It has a layer of its own, so it isn't drawn again for that.
 * Fingers find it at its final place.
 */
internal fun Modifier.shifted(way: ContentDrawScope.() -> Float) =
    drawWithContent { translate(top = way()) { this@drawWithContent.drawContent() } }.graphicsLayer()

/**
 * With [gone] something can still be seen, but is no longer there for fingers, keys and screen readers.
 * If it had the focus, [next] gets it.
 */
@Composable
internal fun Modifier.inert(gone: Boolean, next: FocusRequester? = null): Modifier {
    val focus = LocalFocusManager.current
    var inside by remember { mutableStateOf(false) }
    if (gone) LaunchedEffect(Unit) { if (inside) next?.requestFocus() ?: focus.clearFocus(force = true) }
    return onFocusChanged { inside = it.hasFocus }.focusProperties { onEnter = { if (gone) cancelFocusChange() } }.focusGroup().then(
        if (!gone) Modifier else Modifier.clearAndSetSemantics {}.pointerInput(Unit) {
            awaitPointerEventScope { while (true) for (change in awaitPointerEvent(PointerEventPass.Initial).changes) change.consume() }
        },
    )
}

/**
 * Takes the focus from something that is gone or closed. Keys do nothing here, and the next step leads to what comes after it.
 * It is only there if [needed].
 */
@Composable
internal fun Nowhere(focus: FocusRequester, needed: () -> Boolean) {
    var kept by remember { mutableStateOf(false) }
    val here = Modifier.onFocusChanged { kept = it.isFocused }.focusProperties { canFocus = kept || needed() }
    Spacer(here.focusRequester(focus).focusTarget())
}

/** Fingers reach what is behind something that can still be seen: it is laid out beside the window and only drawn at its place. */
internal fun Modifier.outOfReach() = drawWithContent {
    translate(left = -2 * size.width) { this@drawWithContent.drawContent() }
}.layout { thing, constraints ->
    val placed = thing.measure(constraints)
    layout(placed.width, placed.height) { placed.place(2 * placed.width, 0) }
}
