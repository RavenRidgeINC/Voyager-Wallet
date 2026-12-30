package com.ravenridge.voyager

import android.util.LruCache
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.CacheDrawScope
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.DrawStyle
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.round

/*
 * The five places where Voyager draws by hand: the sky and the cut edge of the band, the stroke under a tab,
 * and an account's planet, engraved or in pencil.
 */

private class Line(val path: Path, val alpha: Float, val style: DrawStyle)

/** [known] is 0 for a pencil sketch and 1 for a finished engraving. */
private data class Plate(val network: Network, val radius: Float, val known: Float, val dark: Boolean, val density: Float)

/** A list shows the same few planets again and again. */
private val plates = object : LruCache<Plate, List<Line>>(48) {
    override fun create(plate: Plate) = engrave(plate)
}

/** Reads the shapes from Rust, which are described at [NativeWallet.planet]. */
private fun engrave(plate: Plate): List<Line> {
    val shapes = NativeWallet.planet(plate.network.id, plate.radius, 1.2f + plate.network.ordinal, plate.known, plate.dark, 0)
    val lines = mutableListOf<Line>()
    var at = 0
    while (at + 4 <= shapes.size) {
        val points = at + 4
        val end = points + shapes[at + 3].toInt() * 2
        if (end < points || end > shapes.size) break
        val path = Path()
        for (point in points until end step 2) {
            val x = shapes[point] * plate.density
            val y = shapes[point + 1] * plate.density
            if (point == points) path.moveTo(x, y) else path.lineTo(x, y)
        }
        if (shapes[at + 2] != 0f) path.close()
        val width = shapes[at + 1]
        lines += Line(path, shapes[at].coerceIn(0f, 1f), if (width > 0f) Stroke(width * plate.density) else Fill)
        at = end
    }
    return lines
}

private fun DrawScope.planet(plate: Plate, center: Offset, color: Color) = translate(center.x, center.y) {
    // What is between a sketch and an engraving is seen for one frame only.
    val lines = if (plate.known > 0f && plate.known < 1f) engrave(plate) else plates[plate]
    for (line in lines) drawPath(line.path, color, line.alpha, line.style)
}

/**
 * An account's planet: engraved with a balance, a pencil sketch without one. The words next to it say the same.
 * [known] runs while the one becomes the other.
 */
@Composable
internal fun Planet(network: Network, size: Dp, modifier: Modifier = Modifier, sketch: Boolean = false, known: Clock? = null) {
    val colors = LocalPalette.current
    Spacer(modifier.size(size).drawBehind {
        val done = known?.at ?: if (sketch) 0f else 1f
        planet(Plate(network, size.value * mix(0.37f, 0.46f, done), done, colors.dark, density), center, colors.planet)
    })
}

private val chalk = Color(0xFFAAC4FF)

/** The hairline of everything around the planets. */
private fun Density.fine() = if (density >= 1.5f) 0.75f * density else density

/**
 * Behind the header of the two home pages: one large planet and its orbits, cropped by the top right corner.
 * [top] is where the page begins below the phone's own icons.
 */
@Composable
internal fun Sky(page: Page, top: Dp, modifier: Modifier) = Box(modifier) {
    val faint = LocalPalette.current.faint
    val radius = 98.7f
    val middle: Density.(Float) -> Offset = { width ->
        val right = if (width < 345.dp.toPx()) 5.dp else 21.dp
        Offset(width - right.toPx(), (top + 13.dp).toPx())
    }
    Spacer(
        Modifier.fillMaxSize().orbitLayer(page).clipToBounds().drawWithCache {
            val center = middle(size.width)
            val turn = Matrix().apply {
                translate(center.x, center.y)
                rotateZ(-15f)
                scale(density * 420 / 680, density * 420 / 680)
            }
            val path = { build: Path.() -> Unit -> Path().apply(build).apply { transform(turn) } }
            val orbit = path { addOval(Rect(-318f, -104f, 318f, 104f)) }
            val second = path { addOval(Rect(-310f, -99f, 310f, 99f)) }
            val third = path { addOval(Rect(Offset.Zero, 175f)) }
            val axes = path {
                val strokes = listOf(
                    Offset(-330f, 0f) to Offset(330f, 0f), Offset(0f, -240f) to Offset(0f, 240f),
                    Offset(-250f, 63f) to Offset(-250f, 75f), Offset(-256f, 69f) to Offset(-244f, 69f),
                )
                for ((from, to) in strokes) {
                    moveTo(from.x, from.y)
                    lineTo(to.x, to.y)
                }
            }
            val dashes = { lengths: List<Int> ->
                Stroke(fine(), pathEffect = PathEffect.dashPathEffect(FloatArray(lengths.size) { lengths[it].dp.toPx() }))
            }
            // The lines are gone before they reach the text.
            val left = center.x - 210.dp.toPx()
            val ink = Brush.horizontalGradient(listOf(Color.Transparent, chalk), left + 122.dp.toPx(), left + 172.dp.toPx())
            val disc = Path().apply { addOval(Rect(center, radius.dp.toPx())) }
            onDrawBehind {
                clipPath(disc, ClipOp.Difference) {
                    for (line in listOf(orbit, axes)) drawPath(line, ink, faint, Stroke(fine()))
                    drawPath(second, ink, faint, dashes(listOf(3, 5)))
                    drawPath(third, ink, faint, dashes(listOf(14, 4, 2, 4)))
                }
            }
        },
    )
    // A layer of its own, apart from the orbits behind it.
    Spacer(
        Modifier.layout { planet, room ->
            val placed = planet.measure(Constraints())
            val corner = middle(room.maxWidth.toFloat()) - Offset(placed.width / 2f, placed.height / 2f)
            layout(room.maxWidth, room.maxHeight) { placed.place(corner.round()) }
        }.globeLayer(page, share = 0.94f).size(210.dp).drawBehind {
            planet(Plate(Network.NEAR, radius, known = 1f, dark = true, density), center, Color(0xFF7F9FF0))
        },
    )
}

/** The cuts along the lower edge of the band. */
internal fun CacheDrawScope.cuts() = Path().apply {
    for (start in 0..(size.width / density / 31).toInt()) {
        for ((x, rise) in listOf(0 to 5, 5 to 6, 10 to 4, 15 to 7, 20 to 5, 25 to 5)) {
            moveTo((start * 31 + x) * density, 0f)
            relativeLineTo(rise * density, -rise * density)
        }
    }
}

/** The band down to its [edge]. */
internal fun DrawScope.band(colors: Palette, cuts: Path, edge: Float) {
    drawRect(colors.band, size = Size(size.width, maxOf(0f, edge)))
    translate(top = edge) { drawPath(cuts, chalk, colors.faint, Stroke(fine())) }
}

/** Under the chosen tab, as wide as its word. */
internal fun DrawScope.tabStroke(color: Color, place: Rect) = translate(place.left, place.top) {
    val x = place.width / 100
    val y = density
    val main = Path().apply {
        moveTo(0f, 6 * y)
        quadraticTo(25 * x, 5 * y, 54 * x, 6 * y)
        quadraticTo(83 * x, 7 * y, 100 * x, 6 * y)
    }
    val second = Path().apply {
        moveTo(2 * x, 3 * y)
        quadraticTo(34 * x, 2 * y, 72 * x, 3 * y)
    }
    drawPath(main, color, style = Stroke(2 * density))
    drawPath(second, color, 0.48f, Stroke(fine()))
}
