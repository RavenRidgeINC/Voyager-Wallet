package com.ravenridge.voyager

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale

private val deepTeal = Color(0xFF103A3C)
private val limeGreen = Color(0xFFC1F993)
private val softTeal = Color(0xFFC6DCD9)
private val cardShape = RoundedCornerShape(20.dp)
private val smallShape = RoundedCornerShape(12.dp)
private val lightPalette = lightColorScheme(
    background = Color(0xFFF2F5F1),
    onBackground = Color(0xFF143738),
    surface = Color.White,
    onSurface = Color(0xFF143738),
    surfaceVariant = Color(0xFFDAF0DF),
    onSurfaceVariant = Color(0xFF405E5B),
    primary = Color(0xFF14644F),
    onPrimary = Color.White,
    primaryContainer = deepTeal,
    onPrimaryContainer = limeGreen,
    outline = Color(0xFF5E7872),
    outlineVariant = Color(0xFFC9D9D0),
)
private val darkPalette = darkColorScheme(
    background = Color(0xFF101F20),
    onBackground = Color(0xFFE1EEEA),
    surface = Color(0xFF192D2D),
    onSurface = Color(0xFFE1EEEA),
    surfaceVariant = Color(0xFF274440),
    onSurfaceVariant = Color(0xFFBCCFC8),
    primary = limeGreen,
    onPrimary = Color(0xFF203E1D),
    primaryContainer = Color(0xFF35584A),
    onPrimaryContainer = Color(0xFFE7FFCF),
    outline = Color(0xFF91A9A0),
    outlineVariant = Color(0xFF3C5752),
)

@Composable
internal fun VoyagerTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (isSystemInDarkTheme()) darkPalette else lightPalette,
        content = content,
    )
}

@Composable
internal fun PortfolioScreen(
    snapshot: Snapshot,
    imported: Boolean,
    hidden: Boolean,
    importing: Boolean,
    error: String?,
    onNetwork: (Network) -> Unit,
    onToggleAmounts: () -> Unit,
    onReturnToDemo: () -> Unit,
    onOpenSnapshot: () -> Unit,
) {
    PortfolioFrame {
        WalletHeader()
        PortfolioSummary(snapshot, imported)
        if (!imported) NetworkPicker(snapshot.network, onNetwork)
        BalancesCard(snapshot.balances, hidden, onToggleAmounts)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(
                onClick = onOpenSnapshot,
                enabled = !importing,
                modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp),
            ) {
                Text(if (importing) "Opening snapshot…" else "Open snapshot")
            }
            if (imported) {
                OutlinedButton(
                    onClick = onReturnToDemo,
                    enabled = !importing,
                    modifier = Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp),
                ) {
                    Text("Return to demo")
                }
            } else {
                Text(
                    "Open a local Voyager balance snapshot, up to 4,096 bytes.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (error != null) {
                Surface(
                    shape = smallShape,
                    color = MaterialTheme.colorScheme.errorContainer,
                    contentColor = MaterialTheme.colorScheme.onErrorContainer,
                    modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                ) {
                    Text(error, modifier = Modifier.padding(14.dp), style = MaterialTheme.typography.bodyMedium)
                }
            }
        }
    }
}

@Composable
internal fun WalletUnavailable() {
    PortfolioFrame {
        WalletHeader()
        Surface(shape = cardShape, color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth()) {
            Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    "Wallet unavailable",
                    style = MaterialTheme.typography.headlineSmall,
                    modifier = Modifier.semantics { heading() },
                )
                Text(
                    "Voyager could not start its offline wallet engine.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun PortfolioFrame(content: @Composable () -> Unit) {
    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MaterialTheme.colorScheme.background,
        contentColor = MaterialTheme.colorScheme.onBackground,
    ) {
        Box(modifier = Modifier.safeDrawingPadding(), contentAlignment = Alignment.TopCenter) {
            Column(
                modifier = Modifier.widthIn(max = 600.dp).fillMaxSize()
                    .verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                content()
            }
        }
    }
}

@Composable
private fun WalletHeader() {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Surface(color = deepTeal, shape = smallShape, modifier = Modifier.size(42.dp)) {
            Canvas(Modifier.padding(9.dp)) {
                val compass = Path().apply {
                    moveTo(size.width * 0.9f, size.height * 0.1f)
                    lineTo(size.width * 0.63f, size.height * 0.9f)
                    lineTo(size.width * 0.45f, size.height * 0.55f)
                    lineTo(size.width * 0.1f, size.height * 0.37f)
                    close()
                }
                drawPath(compass, limeGreen, style = Stroke(width = 1.7.dp.toPx()))
                drawLine(
                    limeGreen,
                    Offset(size.width * 0.45f, size.height * 0.55f),
                    Offset(size.width * 0.9f, size.height * 0.1f),
                    strokeWidth = 1.4.dp.toPx(),
                )
            }
        }
        Text(
            "Voyager Wallet",
            style = MaterialTheme.typography.titleLarge,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        Surface(
            shape = CircleShape,
            color = MaterialTheme.colorScheme.surfaceVariant,
            contentColor = MaterialTheme.colorScheme.onSurface,
        ) {
            Text("Offline", modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp), style = MaterialTheme.typography.labelMedium)
        }
    }
}

private val snapshotDate = DateTimeFormatter.ofPattern("MMM d, uuuu, HH:mm:ss 'UTC'", Locale.US)
    .withZone(ZoneOffset.UTC)

@Composable
private fun PortfolioSummary(snapshot: Snapshot, imported: Boolean) {
    Surface(
        modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        color = deepTeal,
        contentColor = Color.White,
        shape = cardShape,
    ) {
        Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
                if (imported) "Imported snapshot" else "Offline demo",
                color = limeGreen,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                snapshot.network.title,
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.semantics { heading() },
            )
            if (imported) {
                val timestamp = remember(snapshot.observedAt) {
                    snapshotDate.format(Instant.ofEpochSecond(snapshot.observedAt))
                }
                Text("Reported on $timestamp", color = softTeal, style = MaterialTheme.typography.bodyMedium)
                Text("Unverified balances from this file. They do not refresh.", color = softTeal, style = MaterialTheme.typography.bodyMedium)
            } else {
                Text("Sample balances only.", color = softTeal, style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
}

@Composable
private fun NetworkPicker(selected: Network, onNetwork: (Network) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            "Networks",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.semantics { heading() },
        )
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val fontScale = LocalDensity.current.fontScale
            val columns = when {
                maxWidth >= 440.dp && fontScale <= 1.3f -> 3
                maxWidth >= 300.dp && fontScale <= 1.5f -> 2
                else -> 1
            }
            Column(Modifier.selectableGroup(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (row in Network.entries.chunked(columns)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (network in row) {
                            NetworkOption(network, network == selected, { onNetwork(network) }, Modifier.weight(1f))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun NetworkOption(network: Network, selected: Boolean, onSelect: () -> Unit, modifier: Modifier) {
    val colors = MaterialTheme.colorScheme
    Surface(
        modifier = modifier.clip(smallShape).selectable(selected, onClick = onSelect, role = Role.RadioButton),
        color = if (selected) colors.primaryContainer else colors.surface,
        contentColor = if (selected) colors.onPrimaryContainer else colors.onSurface,
        shape = smallShape,
        border = if (selected) null else BorderStroke(1.dp, colors.outlineVariant),
    ) {
        Box(
            Modifier.defaultMinSize(minHeight = 48.dp).padding(horizontal = 7.dp, vertical = 7.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(network.title, style = MaterialTheme.typography.labelLarge, textAlign = TextAlign.Center)
        }
    }
}

@Composable
private fun BalancesCard(balances: List<Balance>, hidden: Boolean, onToggleAmounts: () -> Unit) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = cardShape,
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column {
            BalancesHeader(hidden, onToggleAmounts)
            for (balance in balances) {
                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                BalanceRow(balance, hidden)
            }
        }
    }
}

@Composable
private fun BalancesHeader(hidden: Boolean, onToggleAmounts: () -> Unit) {
    val title: @Composable (Modifier) -> Unit = { modifier ->
        Text(
            "Balances",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            modifier = modifier.semantics { heading() },
        )
    }
    val toggle: @Composable () -> Unit = {
        OutlinedButton(onClick = onToggleAmounts, modifier = Modifier.defaultMinSize(minHeight = 48.dp)) {
            Text(if (hidden) "Show amounts" else "Hide amounts", textAlign = TextAlign.Center)
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp)) {
        if (maxWidth < 250.dp || LocalDensity.current.fontScale > 1.4f) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp), modifier = Modifier.padding(top = 6.dp)) {
                title(Modifier)
                toggle()
            }
        } else {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                title(Modifier.weight(1f))
                toggle()
            }
        }
    }
}

@Composable
private fun BalanceRow(balance: Balance, hidden: Boolean) {
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp)) {
        val stacked = maxWidth < 300.dp || LocalDensity.current.fontScale > 1.3f ||
            (!hidden && balance.amount.length > 20)
        if (stacked) {
            Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                AssetLabel(balance.symbol)
                BalanceAmount(balance.amount, hidden, TextAlign.Start, Modifier.fillMaxWidth())
            }
        } else {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                AssetLabel(balance.symbol, Modifier.weight(1f))
                BalanceAmount(balance.amount, hidden, TextAlign.End, Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun AssetLabel(symbol: String, modifier: Modifier = Modifier) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Surface(
            modifier = Modifier.size(28.dp).clearAndSetSemantics {},
            shape = CircleShape,
            color = MaterialTheme.colorScheme.surfaceVariant,
            contentColor = MaterialTheme.colorScheme.onSurface,
        ) {
            Box(contentAlignment = Alignment.Center) {
                Text(symbol.take(1), style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold)
            }
        }
        Text(symbol, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun BalanceAmount(amount: String, hidden: Boolean, alignment: TextAlign, modifier: Modifier) {
    if (hidden) {
        Text(
            "Amount hidden",
            modifier = modifier,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            style = MaterialTheme.typography.bodyMedium,
            textAlign = alignment,
        )
    } else {
        Text(
            amount,
            modifier = modifier,
            style = MaterialTheme.typography.bodyLarge,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.Medium,
            letterSpacing = 0.sp,
            textAlign = alignment,
        )
    }
}
