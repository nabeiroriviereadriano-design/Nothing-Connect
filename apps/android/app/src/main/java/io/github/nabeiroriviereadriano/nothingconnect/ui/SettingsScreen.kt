package io.github.nabeiroriviereadriano.nothingconnect.ui

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.annotation.SuppressLint
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.app.NotificationManagerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import io.github.nabeiroriviereadriano.nothingconnect.BuildConfig
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.core.I18n
import io.github.nabeiroriviereadriano.nothingconnect.core.Notifs
import io.github.nabeiroriviereadriano.nothingconnect.core.Updater
import io.github.nabeiroriviereadriano.nothingconnect.notif.NotifListener
import io.github.nabeiroriviereadriano.nothingconnect.service.ConnectionService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
fun SwitchRow(title: String, hint: String?, checked: Boolean, onChange: (Boolean) -> Unit) {
    // Toute la ligne se touche, pas seulement l'interrupteur.
    Row(
        Modifier.fillMaxWidth().heightIn(min = TOUCH).clip(RoundedCornerShape(12.dp))
            .toggleable(checked, role = Role.Switch, onValueChange = onChange).padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f)) {
            Text(title)
            hint?.let { Text(it, color = Nc.Muted, style = MaterialTheme.typography.bodyMedium) }
        }
        Switch(checked, null, colors = SwitchDefaults.colors(checkedTrackColor = Nc.White, checkedThumbColor = Nc.Black, uncheckedTrackColor = Nc.Black, uncheckedBorderColor = Nc.Line))
    }
}

/** Autorisations nécessaires, chacune expliquée ; affichées tant qu'elles manquent. */
@SuppressLint("BatteryLife")
@Composable
fun Permissions() {
    val ctx = LocalContext.current
    var tick by remember { mutableIntStateOf(0) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(Unit) { lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { tick++ } }
    // Réévalué à chaque retour sur l'écran (l'utilisateur revient des réglages Android).
    val (notifAccess, dnd, battery) = remember(tick) {
        Triple(
            NotificationManagerCompat.getEnabledListenerPackages(ctx).contains(ctx.packageName),
            ctx.getSystemService(NotificationManager::class.java).isNotificationPolicyAccessGranted,
            ctx.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(ctx.packageName),
        )
    }
    if (notifAccess && dnd && battery) return
    Panel {
        Text(tr("Autorisations"), style = MaterialTheme.typography.titleMedium)
        if (!notifAccess) {
            Text(tr("Accès aux notifications : pour afficher vos notifications et contrôler la musique depuis le PC."), color = Nc.Muted)
            Secondary(tr("Autoriser l'accès"), modifier = Modifier.fillMaxWidth()) {
                val intent = if (Build.VERSION.SDK_INT >= 30) {
                    Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS).putExtra(
                        Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, ComponentName(ctx, NotifListener::class.java).flattenToString())
                } else {
                    Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
                }
                ctx.startActivity(intent)
            }
        }
        if (!battery) {
            Text(tr("Sans restriction de batterie : pour que la connexion tienne quand le téléphone est en veille. Android peut sinon couper l'application."), color = Nc.Muted)
            Secondary(tr("Ne pas restreindre"), modifier = Modifier.fillMaxWidth()) {
                ctx.startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${ctx.packageName}")))
            }
        }
        if (!dnd) {
            Text(tr("Accès « Ne pas déranger » (facultatif) : pour l'activer depuis le PC."), color = Nc.Muted)
            Secondary(tr("Autoriser"), modifier = Modifier.fillMaxWidth()) { ctx.startActivity(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS)) }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(onPair: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val devices by Core.devices.collectAsStateWithLifecycle()
    var service by remember { mutableStateOf(Core.prefs.serviceEnabled) }
    var shareNotifs by remember { mutableStateOf(Core.prefs.shareNotifications) }
    var clip by remember { mutableStateOf(Core.prefs.receiveClipboard) }
    var updateText by remember { mutableStateOf<String?>(null) }
    var release by remember { mutableStateOf<Updater.Release?>(null) }
    var progress by remember { mutableFloatStateOf(-1f) }
    var removing by remember { mutableStateOf<String?>(null) }

    Text(tr("Réglages"), style = MaterialTheme.typography.headlineMedium)
    Panel {
        Text(tr("Langue"), style = MaterialTheme.typography.titleMedium)
        var language by remember { mutableStateOf(Core.prefs.language) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            I18n.LANGUAGES.forEach { (code, label) ->
                Chip(label.ifEmpty { tr("Langue du téléphone") }, code == language) {
                    language = code
                    Core.prefs.language = code
                    I18n.apply(code)
                    Notifs.createChannels(ctx)
                }
            }
        }
    }
    Panel {
        SwitchRow(tr("Rester connecté en arrière-plan"), tr("Notification permanente discrète tant que c'est activé."), service) {
            service = it
            Core.prefs.serviceEnabled = it
            if (it) ConnectionService.start(ctx) else ConnectionService.stop(ctx)
        }
        SwitchRow(tr("Envoyer les notifications au PC"), tr("Le choix des applications se fait depuis le PC."), shareNotifs) {
            shareNotifs = it
            Core.prefs.shareNotifications = it
        }
        SwitchRow(tr("Recevoir le presse-papiers du PC"), tr("Quand le partage du presse-papiers est activé sur le PC, le texte copié sur le PC est copié ici."), clip) {
            clip = it
            Core.prefs.receiveClipboard = it
        }
    }
    Panel {
        Text(tr("PC associés"), style = MaterialTheme.typography.titleMedium)
        devices.forEach { pc ->
            Row(Modifier.heightIn(min = TOUCH), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(pc.name)
                    Text(tr("Version {version}", "version" to (pc.appVersion ?: tr("inconnue"))), color = Nc.Muted, style = MaterialTheme.typography.bodyMedium)
                }
                TextButton({ removing = pc.id }) { Text(tr("Supprimer"), color = Nc.Red) }
            }
        }
        Secondary(tr("Associer un autre PC"), modifier = Modifier.fillMaxWidth()) { onPair() }
        Text(tr("Empreinte de ce téléphone : {empreinte}", "empreinte" to Core.node.fingerprint()), color = Nc.Muted, style = MaterialTheme.typography.bodyMedium)
    }
    Panel {
        Text(tr("Photos sur le PC"), style = MaterialTheme.typography.titleMedium)
        var galleryTick by remember { mutableIntStateOf(0) }
        val withAccess = remember(devices, galleryTick) { devices.filter { Core.prefs.galleryKey(it.id) != null } }
        if (withAccess.isEmpty()) {
            Text(tr("Aucun PC ne peut voir vos photos. Depuis la page Photos du PC, le téléphone vous demandera votre accord."), color = Nc.Muted)
        }
        withAccess.forEach { pc ->
            Row(Modifier.heightIn(min = TOUCH), verticalAlignment = Alignment.CenterVertically) {
                Text(pc.name, modifier = Modifier.weight(1f))
                TextButton({ Core.prefs.setGalleryKey(pc.id, null); galleryTick++ }) { Text(tr("Retirer l'accès"), color = Nc.Red) }
            }
        }
    }
    Panel {
        Text(tr("Mises à jour"), style = MaterialTheme.typography.titleMedium)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(tr("Version installée"), color = Nc.Muted)
            DotText(BuildConfig.VERSION_NAME.replace('.', ' '), dot = 3.dp)
        }
        updateText?.let { Text(it, color = Nc.Muted) }
        if (progress >= 0f) LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth(), color = Nc.White, trackColor = Nc.Line)
        val rel = release
        if (rel == null) {
            Secondary(tr("Rechercher une mise à jour"), modifier = Modifier.fillMaxWidth()) {
                updateText = tr("Recherche…")
                scope.launch {
                    val r = withContext(Dispatchers.IO) { runCatching { Updater.check() } }
                    release = r.getOrNull()
                    updateText = when {
                        r.isFailure -> tr("Vérification impossible : {erreur}", "erreur" to r.exceptionOrNull()?.message)
                        release == null -> tr("Vous avez la dernière version.")
                        else -> tr("Version {version} disponible. Vos PC associés et réglages sont conservés.", "version" to release!!.version)
                    }
                }
            }
        } else {
            Primary(tr("Installer la version {version}", "version" to rel.version), enabled = progress < 0f, modifier = Modifier.fillMaxWidth()) {
                progress = 0f
                scope.launch {
                    val r = withContext(Dispatchers.IO) { runCatching { Updater.downloadAndInstall(ctx, rel) { p -> progress = p } } }
                    progress = -1f
                    r.exceptionOrNull()?.let { updateText = it.message }
                }
            }
        }
    }
    removing?.let { id ->
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text(tr("Supprimer ce PC ?")) },
            text = { Text(tr("Les clés sont révoquées des deux côtés. Il faudra l'associer à nouveau.")) },
            confirmButton = { TextButton({ Core.call { Core.node.removeDevice(id) }; removing = null }) { Text(tr("Supprimer"), color = Nc.Red) } },
            dismissButton = { TextButton({ removing = null }) { Text(tr("Annuler")) } },
        )
    }
}
