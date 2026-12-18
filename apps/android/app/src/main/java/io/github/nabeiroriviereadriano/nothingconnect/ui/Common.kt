package io.github.nabeiroriviereadriano.nothingconnect.ui

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Hauteur minimale d'une zone à toucher (recommandation Android : 48 dp). */
val TOUCH = 48.dp

@Composable
fun Panel(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(Nc.Surface).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        content = content,
    )
}

@Composable
fun StatusDot(live: Boolean) {
    Box(Modifier.size(8.dp).background(if (live) Nc.Red else Nc.Line, CircleShape))
}

@Composable
fun Primary(text: String, enabled: Boolean = true, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Button(onClick, modifier.heightIn(min = TOUCH), enabled = enabled, colors = ButtonDefaults.buttonColors(containerColor = Nc.White, contentColor = Nc.Black)) {
        Text(text, textAlign = TextAlign.Center)
    }
}

@Composable
fun Secondary(text: String, enabled: Boolean = true, danger: Boolean = false, modifier: Modifier = Modifier, onClick: () -> Unit) {
    OutlinedButton(onClick, modifier.heightIn(min = TOUCH), enabled = enabled, colors = ButtonDefaults.outlinedButtonColors(contentColor = if (danger) Nc.Red else Nc.White)) {
        Text(text, textAlign = TextAlign.Center)
    }
}

/** Puce sélectionnable (langue, PC visé), assez haute pour le pouce. */
@Composable
fun Chip(text: String, selected: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .heightIn(min = TOUCH)
            .clip(RoundedCornerShape(50))
            .background(if (selected) Nc.White else Nc.Surface2)
            .clickable(role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 18.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = if (selected) Nc.Black else Nc.White, maxLines = 1)
    }
}

/** Pictogrammes en matrice de points 7×7, les mêmes que sur le PC. */
private val ICONS = mapOf(
    "home" to listOf("...1...", "..111..", ".11111.", "1111111", ".1...1.", ".1...1.", ".11111."),
    "share" to listOf("...1...", "..111..", ".1.1.1.", "...1...", "...1...", "1.....1", "1111111"),
    "transfer" to listOf(".1.....", "111....", ".1...1.", ".1...1.", ".1...1.", "....111", ".....1."),
    "gear" to listOf("..1.1..", ".11111.", "11...11", ".1...1.", "11...11", ".11111.", "..1.1.."),
    "clipboard" to listOf("..111..", "1111111", "1.....1", "1.111.1", "1.....1", "1.111.1", "1111111"),
    "present" to listOf("1111111", "1..1..1", "1..11.1", "1..1..1", "1111111", "..1.1..", ".1...1."),
    "speaker" to listOf("...1...", "..11.1.", "1111..1", "1111..1", "1111..1", "..11.1.", "...1..."),
    "monitor" to listOf("1111111", "1.....1", "1.....1", "1.....1", "1111111", "...1...", ".11111."),
    "image" to listOf("1111111", "1.....1", "1....11", "1..1..1", "1.111.1", "1111111", "1111111"),
)

@Composable
fun DotIcon(name: String, size: Dp = 20.dp, color: Color = LocalContentColor.current, modifier: Modifier = Modifier) {
    val grid = ICONS[name] ?: return
    Canvas(modifier.size(size)) {
        val p = this.size.width / 7f
        grid.forEachIndexed { y, row ->
            row.forEachIndexed { x, c -> if (c == '1') drawCircle(color, p * 0.38f, Offset((x + 0.5f) * p, (y + 0.5f) * p)) }
        }
    }
}

/**
 * Grande tuile d'action rapide : tout le pavé se touche, avec un retour haptique.
 * Allumée (fond blanc) quand l'action est en cours, comme le son du PC.
 */
@Composable
fun ActionTile(
    icon: String,
    title: String,
    hint: String?,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    on: Boolean = false,
    onClick: () -> Unit,
) {
    val view = LocalView.current
    val fg = if (on) Nc.Black else Nc.White
    Column(
        modifier
            .heightIn(min = 112.dp)
            .clip(RoundedCornerShape(24.dp))
            .background(if (on) Nc.White else Nc.Surface)
            .clickable(enabled = enabled, role = if (on) Role.Switch else Role.Button) {
                view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                onClick()
            }
            .alpha(if (enabled) 1f else 0.4f)
            .padding(18.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        DotIcon(icon, 22.dp, color = if (on) Nc.Red else fg)
        Column(Modifier.padding(top = 14.dp)) {
            Text(title, color = fg, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            hint?.let { Text(it, color = if (on) Nc.Black.copy(alpha = 0.6f) else Nc.Muted, style = MaterialTheme.typography.bodyMedium, maxLines = 2, overflow = TextOverflow.Ellipsis) }
        }
    }
}

fun bytes(n: Long): String {
    val u = if (io.github.nabeiroriviereadriano.nothingconnect.core.I18n.lang == "fr") listOf("o", "Ko", "Mo", "Go", "To") else listOf("B", "KB", "MB", "GB", "TB")
    var v = n.toDouble()
    var i = 0
    while (v >= 1000 && i < u.size - 1) { v /= 1000; i++ }
    return (if (v < 10 && i > 0) "%.1f".format(v) else "%.0f".format(v)) + " " + u[i]
}

/** État d'un transfert dans la langue choisie. */
fun stateLabel(state: String): String = when (state) {
    "offered" -> tr("En attente du PC")
    "waiting" -> tr("À accepter")
    "running" -> tr("En cours")
    "paused" -> tr("En pause")
    "interrupted" -> tr("Interrompu, reprise à la reconnexion")
    "completed" -> tr("Terminé")
    "failed" -> tr("Échec")
    "cancelled" -> tr("Annulé")
    "rejected" -> tr("Refusé")
    else -> state
}
