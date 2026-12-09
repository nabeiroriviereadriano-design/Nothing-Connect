package io.github.nabeiroriviereadriano.nothingconnect.ui

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.os.Bundle
import android.os.SystemClock
import android.os.VibrationEffect
import android.os.Vibrator
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.core.PcDevice
import kotlinx.coroutines.delay
import org.json.JSONObject

/**
 * Télécommande de présentation : envoie au PC les touches d'un pointeur de présentation
 * (Page suivante / précédente, F5, Maj+F5, Échap, B). Les touches volume + et − passent aux
 * diapositives tant que cet écran est ouvert ; l'écran reste allumé.
 */
class PresenterActivity : ComponentActivity() {
    /** PC visé (connecté et compatible), choisi dans l'écran s'il y en a plusieurs. */
    private var target: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        Core.start()
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        setContent { NcTheme { Presenter(onTarget = { target = it }, send = ::send) } }
    }

    private fun send(key: String) {
        val pc = target ?: return
        Core.send(pc, JSONObject().put("t", "present_key").put("key", key))
        window.decorView.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        val key = when (keyCode) {
            KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_PAGE_DOWN -> "next"
            KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_PAGE_UP -> "prev"
            else -> return super.onKeyDown(keyCode, event)
        }
        // Touche maintenue : une seule diapositive.
        if (event.repeatCount == 0) send(key)
        return true
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean = when (keyCode) {
        KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_VOLUME_DOWN,
        KeyEvent.KEYCODE_PAGE_DOWN, KeyEvent.KEYCODE_PAGE_UP -> true
        else -> super.onKeyUp(keyCode, event)
    }
}

private val GOALS = listOf(0, 5, 10, 15, 20, 30, 45)

@Composable
private fun Presenter(onTarget: (String?) -> Unit, send: (String) -> Unit) {
    val devices by Core.devices.collectAsStateWithLifecycle()
    val connected by Core.connected.collectAsStateWithLifecycle()
    val online = devices.filter { it.id in connected.keys }
    val usable = online.filter { "presentation" in it.capabilities }
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    val pc: PcDevice? = usable.firstOrNull { it.id == chosen } ?: usable.firstOrNull()
    LaunchedEffect(pc?.id) { onTarget(pc?.id) }

    // Chronomètre : temps cumulé + instant de reprise (0 = arrêté).
    var acc by rememberSaveable { mutableLongStateOf(0L) }
    var since by rememberSaveable { mutableLongStateOf(0L) }
    var goal by rememberSaveable { androidx.compose.runtime.mutableIntStateOf(0) }
    var now by androidx.compose.runtime.remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }
    var alerted by rememberSaveable { mutableStateOf(false) }
    val view = LocalView.current
    LaunchedEffect(since) {
        while (since != 0L) {
            now = SystemClock.elapsedRealtime()
            delay(250)
        }
    }
    val elapsed = acc + if (since != 0L) now - since else 0L
    val over = goal > 0 && elapsed >= goal * 60_000L
    LaunchedEffect(over) {
        if (over && !alerted) {
            alerted = true
            runCatching {
                view.context.getSystemService(Vibrator::class.java)
                    ?.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 300, 200, 300, 200, 600), -1))
            }
        }
    }
    fun startTimer() { if (since == 0L) since = SystemClock.elapsedRealtime() }

    Column(
        Modifier.fillMaxSize().background(Nc.Black).safeDrawingPadding().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // PC visé.
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            StatusDot(pc != null)
            Text(
                when {
                    pc != null -> tr("Présentation sur {nom}", "nom" to pc.name)
                    online.isNotEmpty() -> tr("Mettez NOTHING CONNECT à jour sur le PC (0.7 ou plus)")
                    else -> tr("Aucun PC connecté")
                },
                style = MaterialTheme.typography.titleMedium,
            )
        }
        if (usable.size > 1) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                usable.forEach { d -> Chip(d.name, d.id == pc?.id) { chosen = d.id } }
            }
        }

        // Chronomètre.
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            val m = elapsed / 60_000
            val s = elapsed / 1000 % 60
            DotText("%02d %02d".format(m, s), dot = 6.dp, color = if (over) Nc.Red else Nc.White)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Chip(if (since == 0L) tr("Démarrer") else tr("Pause"), since != 0L) {
                    if (since == 0L) startTimer() else { acc += SystemClock.elapsedRealtime() - since; since = 0L }
                }
                Chip(tr("Remettre à zéro"), false) { acc = 0L; since = 0L; alerted = false; now = SystemClock.elapsedRealtime() }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(tr("Durée"), color = Nc.Muted, modifier = Modifier.padding(end = 4.dp))
            GOALS.forEach { g -> Chip(if (g == 0) "—" else "$g", g == goal) { goal = g; alerted = false } }
        }

        // Grandes touches.
        Pad(tr("Suivante"), Modifier.weight(1f), big = true, enabled = pc != null) { startTimer(); send("next") }
        Pad(tr("Précédente"), Modifier.height(96.dp), enabled = pc != null) { send("prev") }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Pad(tr("Lancer"), Modifier.weight(1f).height(64.dp), small = true, enabled = pc != null) { startTimer(); send("start") }
            Pad(tr("Depuis ici"), Modifier.weight(1f).height(64.dp), small = true, enabled = pc != null) { startTimer(); send("start_here") }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Pad(tr("Écran noir"), Modifier.weight(1f).height(64.dp), small = true, enabled = pc != null) { send("black") }
            Pad(tr("Terminer"), Modifier.weight(1f).height(64.dp), small = true, enabled = pc != null) { send("end") }
        }
        Text(tr("Volume + : suivante · Volume − : précédente"), color = Nc.Muted, style = MaterialTheme.typography.bodyMedium)
        Spacer(Modifier.height(4.dp))
    }
}

@Composable
private fun Pad(
    label: String,
    modifier: Modifier,
    big: Boolean = false,
    small: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    Box(
        modifier
            .fillMaxWidth()
            .background(if (big) Nc.White else Nc.Surface, RoundedCornerShape(if (big) 32.dp else 22.dp))
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = when { !enabled -> Nc.Muted; big -> Nc.Black; else -> Nc.White },
            fontSize = when { big -> 34.sp; small -> 16.sp; else -> 22.sp },
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun Chip(label: String, on: Boolean, onClick: () -> Unit) {
    Box(
        Modifier
            .background(if (on) Nc.White else Nc.Surface2, RoundedCornerShape(50))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 7.dp),
    ) {
        Text(label, color = if (on) Nc.Black else Color.White, style = MaterialTheme.typography.bodyMedium)
    }
}
