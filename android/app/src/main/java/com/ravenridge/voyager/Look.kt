package com.ravenridge.voyager

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.offset
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import kotlin.math.sqrt

/*
 * How Voyager looks: colours, type, and the pieces pages are made of. What is drawn by hand is in Planet.kt,
 * the bottom sheet is in Sheet.kt. System bar and launcher colours are in res/values and res/drawable.
 */

// Colours. Each one has one job.

@Immutable
internal data class Palette(
    /** Light lines on a dark ground. */
    val dark: Boolean,
    val page: Color,
    val sheet: Color,
    /** Behind text somebody types. */
    val field: Color,
    val ink: Color,
    /** Secondary text. */
    val quiet: Color,
    /** Between rows. */
    val line: Color,
    /** Around outlined buttons and signs. */
    val edge: Color,
    /** Around fields. Somebody who sees little has to find them. */
    val frame: Color,
    val action: Color,
    val onAction: Color,
    /** Errors, removal and everything else to be careful with. */
    val warn: Color,
    val warnGround: Color,
    /** Behind a row that is pressed. */
    val tint: Color,
    /** Behind the letters in which two addresses differ. */
    val mark: Color,
    val band: Color,
    val planet: Color = action,
    /** Strength of the hairlines on the band. */
    val faint: Float,
)

private val lightPalette = Palette(
    dark = false,
    page = Color(0xFFFFFFFF), sheet = Color(0xFFFFFFFF), field = Color(0xFFFFFFFF),
    ink = Color(0xFF0C1A3E), quiet = Color(0xFF56617C), line = Color(0xFFE2E6EF), edge = Color(0xFFB9C2D6), frame = Color(0xFF8590AB),
    action = Color(0xFF1449C9), onAction = Color(0xFFFFFFFF),
    warn = Color(0xFF992C10), warnGround = Color(0xFFFFF3EE), tint = Color(0x0F1449C9), mark = Color(0x261449C9),
    band = Color(0xFF0F3596), faint = 0.46f,
)
private val darkPalette = Palette(
    dark = true,
    page = Color(0xFF0B1226), sheet = Color(0xFF121B35), field = Color(0xFF121B35),
    ink = Color(0xFFEEF2FF), quiet = Color(0xFFA3B0CF), line = Color(0xFF222E4F), edge = Color(0xFF435179), frame = Color(0xFF5A6A98),
    action = Color(0xFF8FB3FF), onAction = Color(0xFF0B1226),
    warn = Color(0xFFFFAB8F), warnGround = Color(0xFF2A1A20), tint = Color(0x148FB3FF), mark = Color(0x338FB3FF),
    band = Color(0xFF122A72), faint = 0.56f,
)

/** Text on the band is light in both themes. */
private fun Palette.onBand() = copy(
    dark = true, ink = Color.White, quiet = Color(0xFFC6D5FF), edge = Color(0xFF8FA9EE),
    action = Color(0xFFD1DFFF), planet = Color(0xFFC5D7FF),
)

internal val LocalPalette = staticCompositionLocalOf { lightPalette }

// Type

private val grotesk = FontFamily(
    Font(R.font.schibsted_grotesk_regular, FontWeight.Normal),
    Font(R.font.schibsted_grotesk_medium, FontWeight.Medium),
    Font(R.font.schibsted_grotesk_semibold, FontWeight.SemiBold),
)

private fun type(
    size: Double, weight: FontWeight = FontWeight.Normal, line: Double = 1.45, spacing: Double = 0.0, family: FontFamily = grotesk,
) = TextStyle(
    fontFamily = family, fontSize = size.sp, fontWeight = weight, lineHeight = line.em, letterSpacing = (spacing / size).em,
    // Every line is as high as it says, also the first and the last one.
    platformStyle = PlatformTextStyle(includeFontPadding = false),
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)

/** No tabular figures. In this face they tear amounts apart at the comma. */
internal object Type {
    val body = type(15.0)
    val medium = type(15.0, FontWeight.Medium)
    val strong = type(15.0, FontWeight.SemiBold)
    val brand = type(17.0, FontWeight.SemiBold, spacing = -0.4)
    val title = type(26.0, FontWeight.Medium, 1.2, -0.6)
    val heading = type(16.0, FontWeight.SemiBold, 1.3)
    val sheet = type(18.0, FontWeight.SemiBold, 1.3)
    val input = type(16.0)
    val reading = type(16.0, FontWeight.Medium)
    val note = type(14.0)
    val noteMedium = type(14.0, FontWeight.Medium)
    val noteStrong = type(14.0, FontWeight.SemiBold)
    val amount = type(14.5)
    val amountMedium = type(14.5, FontWeight.Medium)
    val balance = type(18.0, FontWeight.SemiBold, spacing = -0.2)
    val small = type(13.5)
    val tight = type(13.5, line = 1.35)
    val tiny = type(13.0)
    val tinyMedium = type(13.0, FontWeight.Medium)
    val tinyStrong = type(13.0, FontWeight.SemiBold)
    val token = type(11.0, FontWeight.SemiBold)

    /** Totals, from the usual size down. */
    val dollars = listOf(40.0, 34.0, 28.0, 23.0).map { type(it, FontWeight.Medium, 1.2, it * -0.035) }
    val totals = listOf(25.0, 22.0, 19.0, 16.0).map { type(it, FontWeight.Medium, 1.2, it * -0.028) }

    /** Addresses stay in a plain typewriter face so every character can be told apart. */
    val address = type(14.5, line = 1.7, family = FontFamily.Monospace)
    val preview = type(14.0, family = FontFamily.Monospace)
}

internal val gutter = 18.dp
internal val touch = 48.dp
private val widest = 640.dp

/** The corners of buttons, fields and boxes, and of the ground of a row. */
private val corner = 10.dp
internal val rounded = RoundedCornerShape(corner)

@Composable
internal fun VoyagerTheme(content: @Composable () -> Unit) {
    val colors = if (isSystemInDarkTheme()) darkPalette else lightPalette
    val scheme = if (colors.dark) darkColorScheme() else lightColorScheme()
    // Text selection still comes from Material.
    MaterialTheme(scheme.copy(primary = colors.action, background = colors.page, surface = colors.page, onSurface = colors.ink)) {
        Colored(colors, content)
    }
}

@Composable
private fun Colored(colors: Palette, content: @Composable () -> Unit) = CompositionLocalProvider(
    LocalPalette provides colors,
    LocalContentColor provides colors.ink,
    LocalTextStyle provides Type.body,
    content = content,
)

internal object Icons {
    val back = line("M20 12H4m7-7-7 7 7 7")
    val down = line("M6 9l6 6 6-6")
    val add = line("M12 4v16M4 12h16")
    val receive = line("M18 5 6 17M6 6v11h11")
    val send = line("M6 18 18 6M7 6h11v11")
    val file = line("M5 2h9l5 5v15H5z M14 2v6h5M9 12h6m-6 4h6")
    val eye = line("M2 12Q12 -3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0")
    val hide = line("M3 3l18 18M5 7l-3 5q6 9 14 6M9 5q7-2 13 7l-3 4")
    val copy = line("M9 9h12v12H9zM15 5V3H3v12h2")
    val check = line("M4 12l5 5L20 6")
    val close = line("M5 5l14 14M19 5 5 19")
    val logo = icon(32f).addPath(nodes("M0 5h8l8 17L25 5h7L16 32zM12 5h9l-5 10z"), fill = SolidColor(Color.Black)).build()

    private fun icon(side: Float) =
        ImageVector.Builder(defaultWidth = 18.dp, defaultHeight = 18.dp, viewportWidth = side, viewportHeight = side)
    private fun nodes(path: String) = PathParser().parsePathString(path).toNodes()
    private fun line(path: String) = icon(24f)
        .addPath(
            nodes(path), stroke = SolidColor(Color.Black), strokeLineWidth = 1.6f,
            strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
        ).build()
}

@Composable
internal fun Sign(icon: ImageVector, color: Color, size: Dp = 18.dp, modifier: Modifier = Modifier) =
    Icon(icon, contentDescription = null, modifier.size(size), tint = color)

// The page

private val edges @Composable get() = WindowInsets.systemBars.union(WindowInsets.displayCutout)

/** Its ground may be wider, but what is on it stays readable. */
private fun Modifier.readable() = widthIn(max = widest).fillMaxWidth()

/**
 * One page: the band, the text on it and the content below. The three are separate, know nothing of other pages and scroll together.
 * [sky] is for the two home pages, and a [planet] for those of an account. Without a [lead] the band is only the bar with the name.
 */
@Composable
internal fun PageFrame(
    page: Page,
    title: String,
    sky: Boolean = false,
    top: Dp = 16.dp,
    planet: @Composable BoxScope.() -> Unit = {},
    lead: (@Composable ColumnScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = LocalPalette.current
    val insets = edges
    DisposableEffect(page) {
        onDispose {
            page.globe = null
            page.words.clear()
        }
    }
    val sides = insets.only(WindowInsetsSides.Horizontal)
    val status = insets.asPaddingValues().calculateTopPadding()
    Box(Modifier.fillMaxSize().drawBehind { if (page.travel == null) drawRect(colors.page) }.semantics { paneTitle = title }) {
        Column(Modifier.fillMaxSize().verticalScroll(page.scroll).shifted { -page.slipped }.focusRequester(page.focused).focusGroup()) {
            Colored(colors.onBand()) {
                Box(
                    Modifier.fillMaxWidth().onSizeChanged { page.wide = it.width; page.band = it.height }.bandLayer(page, colors),
                    contentAlignment = Alignment.TopCenter,
                ) {
                    // Large text needs the room.
                    if (sky && !largeText) Sky(page, status, Modifier.matchParentSize())
                    Column(Modifier.windowInsetsPadding(sides).padding(top = status).readable()) {
                        Brand(Modifier.barLayer(page))
                        if (lead != null) Box {
                            Box(Modifier.matchParentSize().padding(start = gutter, end = gutter, top = 6.dp), content = planet)
                            Column(
                                Modifier.layer(page).fillMaxWidth().padding(start = gutter, end = gutter, top = 6.dp, bottom = 22.dp),
                                content = lead,
                            )
                        }
                    }
                }
            }
            Column(
                Modifier.windowInsetsPadding(insets.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))
                    .align(Alignment.CenterHorizontally).readable()
                    .layer(page, below = true).padding(start = gutter, end = gutter, top = top, bottom = gutter),
                content = content,
            )
        }
        // The phone's own icons keep their ground while the page scrolls.
        Spacer(Modifier.fillMaxWidth().height(status).background(colors.band))
    }
}

@Composable
private fun Brand(modifier: Modifier) = Row(
    modifier.heightIn(min = 54.dp).padding(horizontal = gutter), Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
) {
    Sign(Icons.logo, LocalPalette.current.ink, 21.dp)
    Text("Voyager Wallet", style = Type.brand)
}

@Composable
internal fun BackLink(text: String, onClick: () -> Unit) = Row(
    Modifier.offset((-5).dp, (-2).dp).reach(y = 4.dp).press(onClick = onClick)
        .sizeIn(minWidth = touch, minHeight = touch).padding(end = 8.dp),
    Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
) {
    Sign(Icons.back, LocalPalette.current.action)
    Text(text, style = Type.medium, color = LocalPalette.current.action)
}

// Layout

/** Text is so large that things next to each other no longer have room. */
internal val largeText @Composable get() = LocalDensity.current.fontScale > 1.3f

/** Lets a control reach into the space around it, so that fingers get 48 dp where the design leaves less. */
internal fun Modifier.reach(x: Dp = 0.dp, y: Dp = 0.dp) = layout { control, constraints ->
    val (left, top) = x.roundToPx() to y.roundToPx()
    val placed = control.measure(constraints.offset(2 * left, 2 * top))
    layout(placed.width - 2 * left, placed.height - 2 * top) { placed.place(-left, -top) }
}

/** Two things on one line if they fit. Otherwise the second goes below the first, still on the right. Nothing is cut off. */
@Composable
internal fun Sides(modifier: Modifier = Modifier, gap: Dp = 14.dp, start: @Composable () -> Unit, end: @Composable () -> Unit) = Layout(
    content = {
        Box { start() }
        Box { end() }
    },
    modifier = modifier.fillMaxWidth(),
) { (first, second), constraints ->
    val space = gap.roundToPx()
    val wanted = first.maxIntrinsicWidth(Constraints.Infinity) + space + second.maxIntrinsicWidth(Constraints.Infinity)
    // Something around this may ask how wide it would like to be.
    val width = if (constraints.hasBoundedWidth) constraints.maxWidth else wanted
    val right = second.measure(Constraints(maxWidth = width))
    val beside = wanted <= width
    val left = first.measure(Constraints(maxWidth = if (beside) width - space - right.width else width))
    val height = maxOf(constraints.minHeight, if (beside) maxOf(left.height, right.height) else left.height + right.height)
    layout(width, height) {
        if (beside) {
            left.placeRelative(0, (height - left.height) / 2)
            right.placeRelative(width - right.width, (height - right.height) / 2)
        } else {
            val above = (height - left.height - right.height) / 2
            left.placeRelative(0, above)
            right.placeRelative(width - right.width, above + left.height)
        }
    }
}

/** Buttons that fill one line, each as wide as it needs and a share of the rest. If they don't fit, each gets its own line. */
@Composable
internal fun ButtonLine(modifier: Modifier = Modifier, content: @Composable () -> Unit) =
    Layout(content, modifier.fillMaxWidth()) { buttons, constraints ->
        val space = 14.dp.roundToPx()
        val room = constraints.maxWidth - space * (buttons.size - 1)
        val wanted = buttons.map { it.maxIntrinsicWidth(Constraints.Infinity) }
        val widths = wanted.map { it + (room - wanted.sum()) / buttons.size }
        val beside = widths.indices.all { widths[it] >= wanted[it] }
        val placed = buttons.mapIndexed { index, button ->
            button.measure(Constraints.fixedWidth(if (beside) widths[index] else constraints.maxWidth))
        }
        val below = 8.dp.roundToPx()
        layout(constraints.maxWidth, if (beside) placed.maxOf { it.height } else placed.sumOf { it.height } + below * (placed.size - 1)) {
            var at = 0
            for (button in placed) {
                if (beside) button.placeRelative(at, 0) else button.placeRelative(0, at)
                at += if (beside) button.width + space else button.height + below
            }
        }
    }

@Composable
internal fun Modifier.lineAbove(visible: Boolean = true): Modifier {
    val color = LocalPalette.current.line
    return if (visible) drawBehind { drawRect(color, size = Size(size.width, 1.dp.toPx())) } else this
}

@Composable
internal fun Modifier.lineBelow(visible: Boolean = true): Modifier {
    val color = LocalPalette.current.line
    return if (visible) drawBehind { drawRect(color, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) } else this
}

// Text

@Composable
internal fun Title(text: String, modifier: Modifier = Modifier) = Text(text, modifier.semantics { heading() }, style = Type.title)

@Composable
internal fun Heading(text: String, modifier: Modifier = Modifier, style: TextStyle = Type.heading) =
    Text(text, modifier.semantics { heading() }, style = style)

@Composable
internal fun Quiet(text: String, style: TextStyle = Type.body, modifier: Modifier = Modifier) =
    Text(text, modifier, LocalPalette.current.quiet, style = style)

/** A sentence below something. A [warn]ing is read out as soon as it appears. */
@Composable
internal fun Note(text: String, warn: Boolean = false, align: TextAlign = TextAlign.Start) = Text(
    text,
    Modifier.padding(top = 10.dp).semantics { if (warn) liveRegion = LiveRegionMode.Polite },
    color = if (warn) LocalPalette.current.warn else LocalPalette.current.quiet, textAlign = align, style = Type.note,
)

/** A heading with something to press on the right. */
@Composable
internal fun SectionTitle(text: String, modifier: Modifier = Modifier, side: @Composable () -> Unit) =
    Sides(modifier, start = { Heading(text) }, end = side)

/** A label and its value. */
@Composable
internal fun Entry(label: String, value: @Composable () -> Unit) = Sides(
    Modifier.semantics(mergeDescendants = true) {}.lineBelow().padding(vertical = 10.dp),
    gap = 16.dp, start = { Quiet(label, Type.amount) }, end = value,
)

// Buttons

/** Something to press. A button gives way a little, a [row] gets a ground that goes this far beyond its sides. */
@Composable
internal fun Modifier.press(
    enabled: Boolean = true, label: String? = null, row: Dp? = null, role: Role = Role.Button, onClick: () -> Unit,
): Modifier {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val gentle = tween<Float>(Timing.PRESS, easing = CubicBezierEasing(0f, 0f, 0.58f, 1f))
    val scale by animateFloatAsState(if (pressed && row == null) 0.97f else 1f, gentle, label = "press")
    val tint = LocalPalette.current.tint
    return graphicsLayer {
        scaleX = scale
        scaleY = scale
    }.focusFrame(interaction, if (row == null) 3.dp else (-1).dp, row ?: 0.dp).drawBehind {
        if (pressed && row != null) rowGround(tint, row)
    }.clickable(interaction, indication = null, enabled, label, role, onClick = onClick)
}

/** Behind a row that is pressed or new. It goes on [beyond] the sides, or its corners would touch what is on the row. */
internal fun DrawScope.rowGround(color: Color, beyond: Dp, top: Float = 0f, bottom: Float = size.height, alpha: Float = 1f) {
    val out = beyond.toPx()
    drawRoundRect(color, Offset(-out, top), Size(size.width + 2 * out, bottom - top), CornerRadius(corner.toPx()), alpha = alpha)
}

/**
 * Shown when a keyboard or switch moves to a control. Touch never focuses these. The middle of its line is [gap] outside of the
 * control, and at the sides of a row as far out as its ground goes [beyond] them.
 */
@Composable
private fun Modifier.focusFrame(interaction: MutableInteractionSource, gap: Dp, beyond: Dp = 0.dp): Modifier {
    val focused by interaction.collectIsFocusedAsState()
    val color = LocalPalette.current.action
    return drawBehind {
        if (!focused) return@drawBehind
        val (x, y) = (gap + beyond).toPx() to gap.toPx()
        val around = Size(size.width + 2 * x, size.height + 2 * y)
        drawRoundRect(color, Offset(-x, -y), around, CornerRadius((corner + gap).toPx()), Stroke(2.dp.toPx()))
    }
}

internal enum class Kind { MAIN, OUTLINED, DANGER }

/**
 * [dimmed] looks as if it did nothing, but says what is missing when it is pressed. [spoken] replaces a text that needs the things
 * around it.
 */
@Composable
internal fun ActionButton(
    text: String, onClick: () -> Unit, modifier: Modifier = Modifier, kind: Kind = Kind.MAIN,
    icon: ImageVector? = null, enabled: Boolean = true, dimmed: Boolean = !enabled, spoken: String? = null,
) {
    val colors = LocalPalette.current
    val color = when (kind) {
        Kind.MAIN -> colors.onAction
        Kind.OUTLINED -> colors.action
        Kind.DANGER -> colors.page
    }
    Row(
        modifier.alpha(if (dimmed) 0.55f else 1f).press(enabled, onClick = onClick).spoken(spoken)
            .then(
                when (kind) {
                    Kind.MAIN -> Modifier.background(colors.action, rounded)
                    Kind.OUTLINED -> Modifier.border(1.dp, colors.edge, rounded)
                    Kind.DANGER -> Modifier.background(colors.warn, rounded)
                },
            )
            .fillMaxWidth().heightIn(min = touch).padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
    ) {
        if (icon != null) Sign(icon, color)
        Text(text, style = Type.strong, color = color, textAlign = TextAlign.Center)
    }
}

/** What a screen reader says in place of the text. */
internal fun Modifier.spoken(text: String?) = if (text == null) this else semantics { contentDescription = text }

/** Smaller actions are plain words. [spoken] replaces words that need the things around them. */
@Composable
internal fun Link(
    text: String, onClick: () -> Unit, modifier: Modifier = Modifier, style: TextStyle = Type.strong,
    warn: Boolean = false, enabled: Boolean = true, before: ImageVector? = null, after: ImageVector? = null, spoken: String? = null,
) {
    val color = if (warn) LocalPalette.current.warn else LocalPalette.current.action
    Row(
        modifier.reach(y = 2.dp).alpha(if (enabled) 1f else 0.55f).press(enabled, onClick = onClick)
            .spoken(spoken)
            .sizeIn(minWidth = touch, minHeight = touch).padding(horizontal = 2.dp, vertical = 6.dp),
        Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
    ) {
        if (before != null) Sign(before, color)
        Text(text, Modifier.weight(1f, fill = false), style = style, color = color)
        if (after != null) Sign(after, color)
    }
}

/** A picture to press. [tight] takes only a line's height in the layout. */
@Composable
internal fun IconButton(
    icon: ImageVector, label: String, onClick: () -> Unit,
    color: Color = LocalPalette.current.action, size: Dp = 18.dp, tight: Boolean = false,
) = Box(
    Modifier.reach(2.dp, if (tight) 10.dp else 2.dp).press(onClick = onClick).size(touch).semantics { contentDescription = label },
    contentAlignment = Alignment.Center,
) { Sign(icon, color, size) }

/** One of the main actions on the band. */
@Composable
internal fun RoundAction(text: String, icon: ImageVector, main: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    val colors = LocalPalette.current
    Column(
        Modifier.alpha(if (enabled) 1f else 0.55f).press(enabled, onClick = onClick).widthIn(min = 80.dp),
        Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally,
    ) {
        val ground = if (main) colors.ink else colors.band
        val edge = if (main) ground else colors.edge
        Box(Modifier.size(50.dp).background(ground, CircleShape).border(1.dp, edge, CircleShape), Alignment.Center) {
            Sign(icon, if (main) lightPalette.band else colors.ink, 22.dp)
        }
        Text(text, style = Type.tinyMedium)
    }
}

/** Two words next to each other. The chosen one has a drawn stroke below it, which moves from one to the other. */
@Composable
internal fun Tabs(motion: Motion, options: Pair<String, String>, chosen: String, onChoose: (String) -> Unit) {
    val colors = LocalPalette.current
    val clock = remember { Clock(motion, if (chosen == options.second) 1f else 0f) }
    var row by remember { mutableStateOf<LayoutCoordinates?>(null) }
    // Where the stroke goes below each word.
    val places = remember { mutableStateListOf(Rect.Zero, Rect.Zero) }
    Row(
        Modifier.selectableGroup().onPlaced { row = it }.drawBehind { tabStroke(colors.action, lerp(places[0], places[1], clock.at)) },
        Arrangement.spacedBy(14.dp),
    ) {
        for ((index, option) in options.toList().withIndex()) {
            val place = { word: LayoutCoordinates -> places[index] = row?.localBoundingBoxOf(word, clipBounds = false) ?: Rect.Zero }
            Tab(option, option == chosen, place) {
                clock.turn(index.toFloat(), Timing.TABS)
                onChoose(option)
            }
        }
    }
}

@Composable
private fun Tab(text: String, chosen: Boolean, onPlaced: (LayoutCoordinates) -> Unit, onChoose: () -> Unit) {
    val colors = LocalPalette.current
    val interaction = remember { MutableInteractionSource() }
    Box(
        Modifier.reach(x = 2.dp).focusFrame(interaction, 1.dp)
            .selectable(chosen, interaction, indication = null, role = Role.Tab, onClick = onChoose)
            .padding(horizontal = 2.dp).sizeIn(minWidth = 44.dp, minHeight = touch),
    ) {
        Text(text, Modifier.align(Alignment.Center), style = Type.strong, color = if (chosen) colors.ink else colors.quiet)
        Box(Modifier.matchParentSize(), Alignment.BottomStart) {
            Spacer(Modifier.padding(bottom = 3.dp).fillMaxWidth().height(9.dp).onPlaced(onPlaced))
        }
    }
}

// Lists

/** Says that something opens. */
@Composable
internal fun Arrow(modifier: Modifier = Modifier, color: Color = LocalPalette.current.ink) = Sign(Icons.down, color, modifier = modifier)

/** A coin's sign. */
@Composable
internal fun Token(coin: String) = Box(Modifier.size(37.dp).border(1.dp, LocalPalette.current.edge, CircleShape), Alignment.Center) {
    // It stays inside its circle, whatever the text size. The name next to it says the same.
    val fixed = with(LocalDensity.current) { 11.dp.toSp() }
    Text(coin, Modifier.clearAndSetSemantics {}, LocalPalette.current.action, style = Type.token.copy(fontSize = fixed), softWrap = false)
}

/** A name with one more fact below it. */
@Composable
internal fun Named(name: String, detail: String, modifier: Modifier = Modifier) = Column(modifier) {
    Text(name, style = Type.strong)
    Quiet(detail, Type.small)
}

/** One of several things to choose from on a sheet. */
@Composable
internal fun Item(
    onClick: () -> Unit, chosen: Boolean? = null, height: Dp = 58.dp, inset: Dp = 8.dp, modifier: Modifier = Modifier,
    content: @Composable RowScope.() -> Unit,
) = Row(
    modifier.then(if (chosen == null) Modifier else Modifier.semantics { selected = chosen })
        .press(row = 0.dp, onClick = onClick).fillMaxWidth().heightIn(min = height).padding(horizontal = inset),
    Arrangement.spacedBy(13.dp), Alignment.CenterVertically,
) {
    content()
    if (chosen == true) Sign(Icons.check, LocalPalette.current.action)
}

// Forms

/** The frame of a text field. The label is part of the field, so screen readers name it. */
@Composable
internal fun FieldFrame(
    label: String, optional: Boolean, placeholder: String?, focused: Boolean, side: (@Composable () -> Unit)?, text: @Composable () -> Unit,
) {
    val colors = LocalPalette.current
    Column {
        Text(
            buildAnnotatedString {
                append(label)
                if (optional) withStyle(SpanStyle(colors.quiet, 14.sp, FontWeight.Normal)) { append(" Optional") }
            },
            style = Type.strong,
        )
        Row(
            Modifier.padding(top = 6.dp).fillMaxWidth().background(colors.field, rounded)
                .border(if (focused) 2.dp else 1.dp, if (focused) colors.action else colors.frame, rounded).heightIn(min = 52.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.weight(1f).padding(horizontal = 14.dp, vertical = 13.dp)) {
                if (placeholder != null) Quiet(placeholder, Type.input)
                text()
            }
            side?.invoke()
        }
    }
}

/** Opens a list to choose from inside a form. */
@Composable
internal fun Picker(text: String, picture: @Composable () -> Unit, onClick: () -> Unit) = Row(
    Modifier.padding(top = 4.dp).reach(y = 2.dp).press(row = 0.dp, role = Role.DropdownList, onClick = onClick)
        .border(1.dp, LocalPalette.current.frame, rounded).fillMaxWidth().heightIn(min = touch).padding(horizontal = 14.dp),
    Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
) {
    picture()
    Text(text, Modifier.weight(1f), style = Type.medium)
    Sign(Icons.down, LocalPalette.current.quiet)
}

/** One of a few answers below each other, which needs a group around it. One that is [taken] says why and can't be chosen. */
@Composable
internal fun Option(text: String, chosen: Boolean, taken: String?, first: Boolean, picture: @Composable () -> Unit, onChoose: () -> Unit) {
    val colors = LocalPalette.current
    Row(
        Modifier.lineAbove(!first).semantics { selected = chosen }
            .press(enabled = taken == null, row = 10.dp, role = Role.RadioButton, onClick = onChoose)
            .fillMaxWidth().heightIn(min = 58.dp).padding(vertical = 6.dp),
        Arrangement.spacedBy(13.dp), Alignment.CenterVertically,
    ) {
        Box(Modifier.alpha(if (taken == null) 1f else 0.5f)) { picture() }
        Column(Modifier.weight(1f)) {
            Text(text, color = if (taken == null) colors.ink else colors.quiet, style = Type.strong)
            if (taken != null) Quiet(taken, Type.small)
        }
        val (width, color) = if (chosen) 6.dp to colors.action else 1.5.dp to colors.frame
        if (taken == null) Box(Modifier.size(20.dp).border(width, color, CircleShape))
    }
}

@Composable
internal fun Tick(checked: Boolean, onChange: (Boolean) -> Unit, text: String) {
    val colors = LocalPalette.current
    val interaction = remember { MutableInteractionSource() }
    val box = RoundedCornerShape(3.dp)
    Row(
        Modifier.focusFrame(interaction, 0.dp)
            .toggleable(checked, interaction, indication = null, role = Role.Checkbox, onValueChange = onChange)
            .fillMaxWidth().heightIn(min = touch),
        Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
    ) {
        val (ground, edge) = if (checked) colors.action to colors.action else colors.field to colors.quiet
        Box(Modifier.size(18.dp).background(ground, box).border(1.dp, edge, box), Alignment.Center) {
            if (checked) Sign(Icons.check, colors.onAction, 14.dp)
        }
        Text(text, style = Type.amount)
    }
}

// Boxes

/** For something that only exists to try things out. */
@Composable
internal fun HelperBox(content: @Composable ColumnScope.() -> Unit) =
    Column(
        Modifier.padding(top = 8.dp).fillMaxWidth().background(LocalPalette.current.tint, rounded).padding(horizontal = 12.dp),
        content = content,
    )

/** Something to stop and read before going on. */
@Composable
internal fun WarningBox(content: @Composable ColumnScope.() -> Unit) = Column(
    Modifier.padding(top = 12.dp).fillMaxWidth().background(LocalPalette.current.warnGround, rounded)
        .padding(horizontal = 16.dp, vertical = 14.dp),
    content = content,
)

/** Black on white in both themes, because not every scanner reads the reverse. */
@Composable
internal fun QrPicture(modules: String, description: String, modifier: Modifier = Modifier) {
    val side = sqrt(modules.length.toDouble()).toInt()
    // Whole pixels, so there are no light seams between the modules. Scanners expect four empty ones around them.
    val density = LocalDensity.current
    val cell = with(density) { (216.dp / (side + 8)).toPx() }.roundToInt()
    Canvas(
        modifier.size(with(density) { (cell * (side + 8)).toDp() }).clip(RoundedCornerShape(6.dp)).background(Color.White)
            .semantics { role = Role.Image; contentDescription = description },
    ) {
        val dark = Path()
        modules.forEachIndexed { index, module ->
            val place = Offset((4f + index % side) * cell, (4f + index / side) * cell)
            if (module == '1') dark.addRect(Rect(place, Size(cell.toFloat(), cell.toFloat())))
        }
        drawPath(dark, Color.Black)
    }
}
