package io.github.nabeiroriviereadriano.nothingconnect.ui

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import io.github.nabeiroriviereadriano.nothingconnect.stream.ControlService

/** Écran du téléphone sur le PC et contrôle à la souris (le son et le presse-papiers sont dans les tuiles). */
@Composable
fun StreamsPanel() {
    val ctx = LocalContext.current
    var tick by remember { mutableIntStateOf(0) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(Unit) { lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { tick++ } }
    val control = remember(tick) { ControlService.instance != null }

    Panel {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            DotIcon("monitor", 20.dp)
            Text(tr("Écran et contrôle depuis le PC"), style = MaterialTheme.typography.titleMedium)
        }
        Text(
            tr("Depuis le PC : page Miroir pour voir ce téléphone (et l'entendre), page Écran étendu pour en faire un second écran. Le téléphone demande votre accord à chaque diffusion."),
            color = Nc.Muted,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            StatusDot(control)
            Text(if (control) tr("Contrôle depuis le PC activé") else tr("Contrôle depuis le PC désactivé"))
        }
        if (!control) {
            Text(
                tr("Pour toucher et taper sur le téléphone depuis le PC, activez « NOTHING CONNECT : contrôle depuis le PC » dans Accessibilité. ") +
                    tr("Si l'option est grisée : Paramètres › Applications › NOTHING CONNECT › menu ⋮ › Autoriser les paramètres restreints."),
                color = Nc.Muted,
            )
            Secondary(tr("Ouvrir Accessibilité"), modifier = Modifier.fillMaxWidth()) { ctx.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) }
        }
        Text(tr("Astuce : ajoutez la tuile « Presse-papiers → PC » aux réglages rapides."), color = Nc.Muted, style = MaterialTheme.typography.bodyMedium)
    }
}
