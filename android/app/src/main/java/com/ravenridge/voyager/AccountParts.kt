package com.ravenridge.voyager

import android.content.ClipData
import android.content.ClipboardManager
import android.os.Build
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

private const val DOTS = "••••"

/** An amount as it is shown, with what is left of it when amounts are hidden. Dollars have no [unit]. */
internal class Shown(val number: String, val unit: String = "") {
    val text get() = "$number $unit".trim()
    val spoken get() = "$unit amount hidden".trim().replaceFirstChar(Char::uppercase)
}

internal fun shown(amount: String, unit: String) = Shown(NativeWallet.grouped(amount), unit)
internal fun Balance.shown() = shown(amount, label)
internal fun worth(balances: List<Balance>) = Shown(dollars(sampleCents(balances)))

/** Every amount on every page goes through here or through [BigAmounts]. Screen readers hear that it is hidden and never the number. */
@Composable
internal fun Amount(
    amount: Shown, hidden: Boolean, style: TextStyle = Type.amount, color: Color = LocalPalette.current.ink,
    after: String = "", align: TextAlign = TextAlign.End,
) {
    val spoken = if (hidden) Modifier.clearAndSetSemantics { contentDescription = amount.spoken + after } else Modifier
    Text((if (hidden) "$DOTS ${amount.unit}".trim() else amount.text) + after, spoken, color, style = style, textAlign = align)
}

/**
 * The totals on the band, in the largest of these sizes in which each fits on a line. What is still too long goes on below.
 * Nothing is cut off.
 */
@Composable
internal fun BigAmounts(
    amounts: List<Shown>, hidden: Boolean, sizes: List<TextStyle>, modifier: Modifier = Modifier, words: Modifier = Modifier,
) {
    val measurer = rememberTextMeasurer()
    val quiet = LocalPalette.current.quiet
    val lines = remember(amounts, hidden, quiet) {
        amounts.map { amount ->
            buildAnnotatedString {
                append(if (hidden) DOTS else amount.number)
                if (amount.unit.isNotEmpty()) withStyle(SpanStyle(quiet, 16.sp, letterSpacing = 0.em)) {
                    withStyle(SpanStyle(letterSpacing = 2.5.sp)) { append(" ") }
                    append(amount.unit)
                }
            }
        }
    }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val style = remember(lines, constraints.maxWidth, measurer) {
            val fits = { size: TextStyle -> lines.all { measurer.measure(it, size, softWrap = false).size.width <= constraints.maxWidth } }
            sizes.firstOrNull(fits) ?: sizes.last()
        }
        Column(words.semantics(mergeDescendants = true) { heading() }) {
            for ((index, line) in lines.withIndex()) {
                val spoken = if (hidden) Modifier.clearAndSetSemantics { contentDescription = amounts[index].spoken } else Modifier
                Text(line, spoken, style = style)
            }
        }
    }
}

/** The start and end of the address or, without one, the number of the account. */
@Composable
internal fun Mark(who: Identity) = Text(who.mark, style = if (who.preview == null) Type.note else Type.preview)

/**
 * Name, network and [Mark], one below the other. If not [always], the mark is only there when another account looks the same without it.
 * A screen reader says all three either way, in [spoken].
 */
@Composable
internal fun Identified(who: Identity, spoken: String = who.spoken, modifier: Modifier = Modifier, always: Boolean = true) =
    Column(modifier.clearAndSetSemantics { contentDescription = spoken }) {
        Named(who.name, who.network)
        if (always || who.twin) Mark(who)
    }

/** Hides every amount in the wallet this [page] belongs to, or shows them again. */
@Composable
internal fun Eye(model: WalletModel, page: Page, color: Color = LocalPalette.current.quiet, tight: Boolean = false) {
    val hidden = model.hidden(page)
    val (icon, label) = if (hidden) Icons.hide to "Show amounts" else Icons.eye to "Hide amounts"
    IconButton(icon, label, { model.hide(page, !hidden) }, color, 20.dp, tight)
}

/**
 * Six characters at a time, so two addresses can be compared by eye. Names are read as words and stay whole.
 * What differs from [unlike] is marked.
 */
@Composable
internal fun Address(address: String, modifier: Modifier = Modifier, unlike: String? = null, align: TextAlign = TextAlign.Start) {
    val colors = LocalPalette.current
    val step = if ('.' in address) address.length else 6
    var laid by remember { mutableStateOf<TextLayoutResult?>(null) }
    Text(
        address.chunked(step).joinToString(" "),
        modifier.drawBehind {
            val text = laid ?: return@drawBehind
            if (unlike != null) for (index in address.indices) if (address[index] != unlike.getOrNull(index)) {
                val at = index + index / step
                val letter = text.getBoundingBox(at)
                val base = text.getLineBaseline(text.getLineForOffset(at))
                drawRect(colors.mark, Offset(letter.left, base - 13.sp.toPx()), Size(letter.width, 17.sp.toPx()))
                drawRect(colors.warn, Offset(letter.left, base + 4.sp.toPx()), Size(letter.width, 2.dp.toPx()))
            }
        },
        style = Type.address, textAlign = align, onTextLayout = { laid = it },
    )
}

/** Android 13 and later show what was copied. On older phones Voyager says so. */
@Composable
internal fun copying(model: WalletModel): (Account) -> Unit {
    val clipboard = LocalContext.current.getSystemService(ClipboardManager::class.java)
    return { account ->
        clipboard.setPrimaryClip(ClipData.newPlainText("Address", account.address))
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) model.copied++
    }
}
