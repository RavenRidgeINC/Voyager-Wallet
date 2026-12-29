package com.ravenridge.voyager

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import kotlin.math.abs

/** A planet on the band: its middle and how wide it is drawn, in pixels. */
internal class Globe(val center: Offset, val across: Float)

/** How far words are from their place, and how much of them can be seen. */
internal class Words(val x: Float, val alpha: Float)

/**
 * How the words of two pages change over, and nothing else: the old ones leave to the left and fade, then the new ones come from the
 * right. The heading is first, and what is [below] the band follows, so one of the two can always be read. [at] runs from the page below
 * to the one that was [opened].
 */
internal fun Density.words(opened: Boolean, below: Boolean, at: Float): Words {
    val turn = if (below) 0.57f else 0.33f
    val rest = 1 - (if (opened) (at - turn) / 0.22f else (turn - at) / 0.21f).coerceIn(0f, 1f)
    val gone = rest * rest
    return Words((if (below) 24 else 12).dp.toPx() * if (opened) gone else -gone, 1 - gone)
}

/**
 * One page takes the place of another. Both are laid out at their final place and only drawn elsewhere, so fingers and screen readers
 * find the new page where it will be from the first frame on, and nothing is laid out for a frame. The progress goes from 0, where
 * [first] is at rest, to 1, where [second] is, which was opened from it.
 */
@Stable
internal class Travel(motion: Motion, val first: Page, val second: Page, val from: Page) {
    val clock = Clock(motion, if (from === first) 0f else 1f)

    private var clear: Boolean? = null

    /** It starts at some speed, because somebody just tapped. Turned around, it keeps the one it has. */
    fun turn(to: Page, done: () -> Unit) {
        val end = if (to === second) 1f else 0f
        val ms = if (to === second && to.screen.account) Timing.OPEN else Timing.PAGE
        clock.turn(end, ms, if (clock.moving) clock.speed else (2 * end - 1) * Timing.START / ms, done = done)
    }

    /** Between the two pages, but a little ahead of the rest. */
    private fun ahead(from: Float, to: Float, at: Float) = mix(from, to, at + 0.52f * at * (1 - at))

    /** Where the band, which both pages share, ends in the window. */
    val edge get() = ahead(first.edge, second.edge, clock.at)

    /** How far the heading or what is [below] the band is from its place. The latter hangs on the edge. */
    fun way(page: Page, below: Boolean, at: Float = clock.at): Float {
        val way = ahead(first.edge, second.edge, at) - page.edge
        return if (below) way else if (way < 0) way * 0.72f else way * 0.38f
    }

    /** The bar with the name stands still. Only if one of the pages is scrolled, it comes or goes with that. */
    fun bar(page: Page, height: Float): Float {
        val (a, b) = listOf(first, second).map { minOf(it.scroll.value.toFloat(), height) }
        return page.scroll.value - ahead(a, b, clock.at)
    }

    /** Between the two home pages the sky stays. */
    private val sky get() = !first.screen.inner && !second.screen.inner

    /**
     * Where the one planet is that both pages draw. If only one of them has a planet, it leaves over the top right corner, or comes from
     * there.
     */
    fun Density.globe(at: Float): Globe? {
        val (a, b) = listOf(first, second).map { page ->
            page.globe?.let { Globe(it.center.copy(y = maxOf(it.center.y - page.scroll.value, -it.across / 2)), it.across) }
        }
        val only = a ?: b ?: return null
        val beside = maxOf(first.wide + maxOf(48.dp.toPx(), only.across * 0.19f + 4.dp.toPx()), only.center.x + 48.dp.toPx())
        val out = Globe(Offset(beside, only.center.y - 70.dp.toPx()), only.across * 0.38f)
        val from = a ?: out
        val to = b ?: out
        val across = mix(from.across, to.across, at)
        if (sky && a != null && b != null) return Globe(Offset(from.center.x, ahead(from.center.y, to.center.y, at)), across)
        if (a == null || b == null) return Globe(lerp(from.center, to.center, at), across)
        // It gets smaller before it comes down, and keeps to the right, clear of the words.
        val x = mix(from.center.x, to.center.x, at) + 28.dp.toPx() * 4 * at * (1 - at)
        return Globe(Offset(x, mix(from.center.y, to.center.y, at * at)), across)
    }

    /** Whether the planet gets there without touching words that can be seen. Long totals can be in its way. */
    fun Density.clear(): Boolean {
        // Here each planet is at its own place, and the next page may not be laid out yet.
        if (clock.at == 0f || clock.at == 1f) return true
        return clear ?: (0..20).all { step ->
            val at = step / 20f
            val globe = globe(at) ?: return@all true
            listOf(first, second).all { page ->
                val words = words(page === second, below = false, at)
                words.alpha < 0.05f || page.words.values.all {
                    val place = it.translate(words.x, way(page, below = false, at) - page.scroll.value)
                    // Above the letters a line has some room.
                    val top = minOf(place.top + 5.dp.toPx(), place.bottom)
                    val near = Offset(globe.center.x.coerceIn(place.left, place.right), globe.center.y.coerceIn(top, place.bottom))
                    (near - globe.center).getDistance() > globe.across / 2
                }
            }
        }.also { clear = it }
    }

    /** Draws the heading or what is [below] the band where it is right now. */
    fun DrawScope.drawWords(page: Page, below: Boolean, draw: () -> Unit) {
        val words = words(page === second, below, clock.at)
        translate(words.x, way(page, below)) { faded(words.alpha, draw) }
    }

    /**
     * Draws the planet of a page. The two are drawn at the same place, and one becomes the other.
     * Without room for that, each one stays with its heading.
     */
    fun DrawScope.drawGlobe(page: Page, draw: () -> Unit) {
        val own = page.globe ?: return
        if (!clear()) return drawWords(page, below = false, draw)
        val globe = globe(clock.at) ?: return
        val over = ((clock.at - 0.55f) / 0.4f).coerceIn(0f, 1f).let { it * it * (3 - 2 * it) }
        val alpha = when {
            first.globe == null || second.globe == null -> 1f
            sky -> if (page === first) 1f else 0f
            else -> if (page === second) over else 1 - over
        }
        withTransform({
            translate(globe.center.x - own.center.x, globe.center.y - own.center.y + page.scroll.value)
            scale(globe.across / own.across, globe.across / own.across, center)
        }) { faded(alpha, draw) }
    }

    /** Draws the orbits of a page. They are only there with the large planet, so they go first and come last. */
    fun DrawScope.drawOrbits(page: Page, draw: () -> Unit) {
        val own = page.globe ?: return
        if (sky && first.globe != null && second.globe != null) {
            if (page === first) translate(top = globe(clock.at)!!.center.y - own.center.y + page.scroll.value) { draw() }
        } else {
            faded((1 - 4 * abs(clock.at - if (page === first) 0f else 1f)).coerceIn(0f, 1f), draw)
        }
    }
}

/** What is drawn is one thing, also where it overlaps. */
private fun DrawScope.faded(alpha: Float, draw: () -> Unit) {
    if (alpha >= 1f) draw() else if (alpha > 0f) drawIntoCanvas {
        it.saveLayer(Rect(-size.width, -size.height, 2 * size.width, 2 * size.height), Paint().apply { this.alpha = alpha })
        draw()
        it.restore()
    }
}

/** Around all pages. During a change this draws what belongs to both: the ground and the band. */
@Composable
internal fun Modifier.stage(model: WalletModel): Modifier {
    val colors = LocalPalette.current
    return drawWithCache {
        val cuts = cuts()
        onDrawWithContent {
            drawRect(colors.page)
            model.travel?.let { band(colors, cuts, it.edge) }
            drawContent()
        }
    }
}

/**
 * The band of a page with everything on it, cut off where it ends right now. This and the other layers aren't drawn again for a frame,
 * only placed.
 */
internal fun Modifier.bandLayer(page: Page, colors: Palette) = drawWithCache {
    val cuts = cuts()
    onDrawWithContent {
        val travel = page.travel
        if (travel == null) {
            band(colors, cuts, size.height)
            drawContent()
        } else {
            clipRect(bottom = maxOf(0f, travel.edge + page.scroll.value)) { this@onDrawWithContent.drawContent() }
        }
    }
}.graphicsLayer()

/**
 * The bar with the name. Both pages have one, and only one is drawn: that of the page that was there first, because the next one may not
 * be laid out yet.
 */
internal fun Modifier.barLayer(page: Page) = drawWithContent {
    val travel = page.travel ?: return@drawWithContent drawContent()
    if (travel.from === page) translate(top = travel.bar(page, size.height)) { this@drawWithContent.drawContent() }
}.graphicsLayer()

/** The heading of a page or, with [below], what is below the band. */
internal fun Modifier.layer(page: Page, below: Boolean = false) = drawWithContent {
    val travel = page.travel ?: return@drawWithContent drawContent()
    // A heading that moves up goes behind the bar with the name.
    clipRect(-size.width, if (below) -size.height else 0f, 2 * size.width, 2 * size.height) {
        with(travel) { drawWords(page, below) { this@drawWithContent.drawContent() } }
    }
}.graphicsLayer()

/**
 * The planet of a page. It is drawn over [share] of its width. For a change of the page it is kept as a picture, which is only moved,
 * scaled and faded.
 */
internal fun Modifier.globeLayer(page: Page, share: Float) = onBand(page) {
    page.globe = Globe(it.center, it.width * share)
}.drawWithContent {
    val travel = page.travel ?: return@drawWithContent drawContent()
    with(travel) { drawGlobe(page) { this@drawWithContent.drawContent() } }
}.graphicsLayer { if (page.travel != null) compositingStrategy = CompositingStrategy.Offscreen }

internal fun Modifier.orbitLayer(page: Page) = drawWithContent {
    val travel = page.travel ?: return@drawWithContent drawContent()
    with(travel) { drawOrbits(page) { this@drawWithContent.drawContent() } }
}.graphicsLayer()

/** Tells where something on the band is while the page isn't scrolled. */
internal fun Modifier.onBand(page: Page, tell: (Rect) -> Unit) = onPlaced {
    tell(Rect(it.positionInRoot() + Offset(0f, Snapshot.withoutReadObservation { page.scroll.value }.toFloat()), it.size.toSize()))
}
