package io.github.nabeiroriviereadriano.nothingconnect.ui

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.Manifest
import android.app.DownloadManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.core.IncomingUi
import io.github.nabeiroriviereadriano.nothingconnect.core.PcDevice
import io.github.nabeiroriviereadriano.nothingconnect.service.ConnectionService
import io.github.nabeiroriviereadriano.nothingconnect.share.OpenFiles
import io.github.nabeiroriviereadriano.nothingconnect.stream.ClipboardSendActivity
import io.github.nabeiroriviereadriano.nothingconnect.stream.DisplayActivity
import io.github.nabeiroriviereadriano.nothingconnect.stream.Streams
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.nc_ffi.NamedInput

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        if (Core.prefs.serviceEnabled && Core.devices.value.isNotEmpty()) ConnectionService.start(this)
        setContent { NcTheme { App() } }
    }
}

private enum class Tab(val icon: String) { Home("home"), Transfers("transfer"), Settings("gear") }

/** Libellé lu à l'affichage, pour suivre un changement de langue. */
private fun Tab.label() = when (this) {
    Tab.Home -> tr("Accueil")
    Tab.Transfers -> tr("Transferts")
    Tab.Settings -> tr("Réglages")
}

private val FINISHED = setOf("completed", "failed", "cancelled", "rejected")

@Composable
private fun App() {
    val ctx = LocalContext.current
    val devices by Core.devices.collectAsStateWithLifecycle()
    val incoming by Core.incoming.collectAsStateWithLifecycle()
    val transfers by Core.transfers.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableStateOf(Tab.Home) }
    var pairing by rememberSaveable { mutableStateOf(false) }
    val snack = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val notifPerm = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    // Chaque onglet garde sa position de défilement.
    val scrolls: Map<Tab, ScrollState> = Tab.entries.associateWith { rememberScrollState() }

    LaunchedEffect(Unit) {
        if (Build.VERSION.SDK_INT >= 33) notifPerm.launch(Manifest.permission.POST_NOTIFICATIONS)
        Core.messages.collect { snack.showSnackbar(it) }
    }

    if (devices.isEmpty() || pairing) {
        PairScreen(onDone = {
            pairing = false
            Core.prefs.serviceEnabled = true
            ConnectionService.start(ctx)
        }, onCancel = if (devices.isEmpty()) null else ({ pairing = false }))
        return
    }

    // Retour : d'abord vers l'accueil, puis on quitte.
    BackHandler(enabled = tab != Tab.Home) { tab = Tab.Home }

    val pending = incoming.size + transfers.values.count { it.state == "running" || it.state == "waiting" }
    Scaffold(
        containerColor = Nc.Black,
        snackbarHost = { SnackbarHost(snack) },
        bottomBar = {
            NavigationBar(containerColor = Nc.Black) {
                Tab.entries.forEach { t ->
                    NavigationBarItem(
                        selected = tab == t,
                        onClick = {
                            // Retoucher l'onglet ouvert remonte en haut.
                            if (tab == t) scope.launch { scrolls.getValue(t).animateScrollTo(0) } else tab = t
                        },
                        icon = {
                            BadgedBox(badge = {
                                if (t == Tab.Transfers && pending > 0) Badge(containerColor = Nc.Red, contentColor = Nc.White) { Text("$pending") }
                            }) { DotIcon(t.icon, 22.dp, color = if (tab == t) Nc.Red else Nc.Muted) }
                        },
                        label = { Text(t.label(), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        colors = NavigationBarItemDefaults.colors(indicatorColor = Nc.Surface2, selectedTextColor = Nc.White, unselectedTextColor = Nc.Muted),
                    )
                }
            }
        },
    ) { pad ->
        Column(
            Modifier.fillMaxSize().padding(pad).verticalScroll(scrolls.getValue(tab)).padding(horizontal = 16.dp, vertical = 20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            when (tab) {
                Tab.Home -> HomeScreen(onPair = { pairing = true }, onTransfers = { tab = Tab.Transfers })
                Tab.Transfers -> TransfersScreen()
                Tab.Settings -> SettingsScreen(onPair = { pairing = true })
            }
        }
    }
}

/** Liaison d'un PC en une phrase. */
private fun linkText(pc: PcDevice, connected: Map<String, String>, refused: Set<String>): String = when {
    pc.id in connected.keys && connected[pc.id]?.startsWith("127.0.0.1") == true -> tr("Connecté par câble USB")
    pc.id in connected.keys -> tr("Connecté en Wi-Fi ({adresse})", "adresse" to connected[pc.id]?.substringBefore(':'))
    pc.id in refused -> tr("Ce PC a révoqué l'association. Associez-le à nouveau.")
    else -> tr("Hors ligne, reconnexion automatique dès qu'il est joignable")
}

@Composable
private fun HomeScreen(onPair: () -> Unit, onTransfers: () -> Unit) {
    val ctx = LocalContext.current
    val devices by Core.devices.collectAsStateWithLifecycle()
    val connected by Core.connected.collectAsStateWithLifecycle()
    val refused by Core.refused.collectAsStateWithLifecycle()
    val incoming by Core.incoming.collectAsStateWithLifecycle()
    val pcAudio by Core.pcAudioOn.collectAsStateWithLifecycle()
    val displayPeer by Streams.displayPeer.collectAsStateWithLifecycle()
    val online = devices.filter { it.id in connected.keys }
    // PC visé par les actions rapides (le premier connecté, ou celui choisi s'il y en a plusieurs).
    var targetId by rememberSaveable { mutableStateOf<String?>(null) }
    val target = online.firstOrNull { it.id == targetId } ?: online.firstOrNull()
    val shown = target ?: devices.firstOrNull() ?: return
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        val pc = target ?: return@rememberLauncherForActivityResult
        if (uris.isNotEmpty()) {
            sendUris(ctx, pc.id, uris)
            onTransfers()
        }
    }

    // En-tête court : le PC et sa liaison, lisibles d'un coup d'œil.
    Column(Modifier.padding(horizontal = 4.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            StatusDot(target != null)
            Text(if (target != null) tr("Connecté") else tr("Hors ligne"), color = Nc.Muted, style = MaterialTheme.typography.bodyMedium)
        }
        Text(shown.name, style = MaterialTheme.typography.headlineMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Text(
            if (target == null && shown.id !in refused) tr("Ouvrez NOTHING CONNECT sur le PC. Les deux appareils doivent être sur le même Wi-Fi.")
            else linkText(shown, connected, refused),
            color = Nc.Muted,
        )
    }
    if (online.size > 1) {
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            online.forEach { pc -> Chip(pc.name, pc.id == target?.id) { targetId = pc.id } }
        }
    }

    // Ce qui attend une réponse passe avant tout le reste.
    incoming.forEach { IncomingCard(it) }
    displayPeer?.let { id ->
        Panel {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                StatusDot(true)
                Text(tr("Écran étendu de {nom} ouvert", "nom" to (devices.firstOrNull { it.id == id }?.name ?: tr("votre PC"))), style = MaterialTheme.typography.titleMedium)
            }
            Text(tr("Il est en pause tant que vous êtes ailleurs sur le téléphone."), color = Nc.Muted)
            Primary(tr("Revenir à l'écran étendu"), modifier = Modifier.fillMaxWidth()) { ctx.startActivity(DisplayActivity.returnIntent(ctx)) }
        }
    }

    // Actions rapides : grandes tuiles, à portée de pouce.
    val ready = target != null
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ActionTile("share", tr("Envoyer des fichiers"), tr("Photos, vidéos, documents"), Modifier.weight(1f).fillMaxHeight(), enabled = ready) {
            picker.launch(arrayOf("*/*"))
        }
        ActionTile("clipboard", tr("Presse-papiers"), tr("Envoyer le texte copié"), Modifier.weight(1f).fillMaxHeight(), enabled = ready) {
            ctx.startActivity(Intent(ctx, ClipboardSendActivity::class.java))
        }
    }
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ActionTile("present", tr("Télécommande"), tr("Diapositives avec les touches volume"), Modifier.weight(1f).fillMaxHeight(), enabled = ready) {
            ctx.startActivity(Intent(ctx, PresenterActivity::class.java))
        }
        ActionTile("speaker", tr("Son du PC"), if (pcAudio) tr("Sur ce téléphone") else tr("Désactivé"), Modifier.weight(1f).fillMaxHeight(), enabled = ready || pcAudio, on = pcAudio) {
            val pc = target
            if (!pcAudio && pc != null) Streams.requestPcAudio(pc.id) else Streams.stopPcAudio()
        }
    }

    Permissions()

    Panel {
        Text(tr("PC associés"), style = MaterialTheme.typography.titleMedium)
        devices.forEach { pc ->
            Row(Modifier.heightIn(min = TOUCH), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                StatusDot(pc.id in connected.keys)
                Column(Modifier.weight(1f)) {
                    Text(pc.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(linkText(pc, connected, refused), color = Nc.Muted, style = MaterialTheme.typography.bodyMedium)
                }
            }
        }
        Secondary(tr("Associer un autre PC"), modifier = Modifier.fillMaxWidth()) { onPair() }
    }
    StreamsPanel()
    Spacer(Modifier.height(8.dp))
}

/** Demande d'envoi du PC : Accepter / Refuser, côte à côte et pleine largeur. */
@Composable
private fun IncomingCard(i: IncomingUi) {
    Panel {
        Text(
            if (i.files.size == 1) tr("Le PC veut vous envoyer {fichier}", "fichier" to i.files[0]) else tr("Le PC veut vous envoyer {n} fichiers", "n" to i.files.size),
            style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis,
        )
        Text(tr("{taille}, enregistrés dans Téléchargements/NOTHING CONNECT", "taille" to bytes(i.total)), color = Nc.Muted)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Secondary(tr("Refuser"), modifier = Modifier.weight(1f)) { Core.call { Core.node.acceptTransfer(i.id, false) } }
            Primary(tr("Accepter"), modifier = Modifier.weight(1f)) { Core.call { Core.node.acceptTransfer(i.id, true) } }
        }
    }
}

/** Envoi depuis le sélecteur de l'appli (même mécanisme que le menu Partager). */
fun sendUris(ctx: android.content.Context, peerId: String, uris: List<Uri>) {
    val pfds = mutableListOf<ParcelFileDescriptor>()
    val inputs = uris.mapNotNull { uri ->
        val pfd = runCatching { ctx.contentResolver.openFileDescriptor(uri, "r") }.getOrNull() ?: return@mapNotNull null
        pfds += pfd
        val name = runCatching {
            ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
        }.getOrNull()
        NamedInput("/proc/self/fd/${pfd.fd}", name)
    }
    val id = Core.sendFiles(peerId, inputs)
    if (id == null) pfds.forEach { runCatching { it.close() } } else OpenFiles.hold(id, pfds)
}

@Composable
private fun TransfersScreen() {
    val ctx = LocalContext.current
    val incoming by Core.incoming.collectAsStateWithLifecycle()
    val transfers by Core.transfers.collectAsStateWithLifecycle()
    Text(tr("Transferts"), style = MaterialTheme.typography.headlineMedium)
    incoming.forEach { IncomingCard(it) }
    if (transfers.isEmpty() && incoming.isEmpty()) {
        Text(tr("Aucun transfert pendant cette session. Partagez un fichier vers « Envoyer au PC » depuis n'importe quelle application."), color = Nc.Muted)
    }
    // En cours d'abord, puis les plus récents.
    transfers.values.reversed().sortedBy { it.state in FINISHED }.forEach { t ->
        Panel {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                DotIcon(if (t.outgoing) "share" else "transfer", 16.dp, color = Nc.Muted)
                Text(t.file ?: tr("Transfert"), maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            }
            LinearProgressIndicator(
                progress = { if (t.total > 0) t.done.toFloat() / t.total else 1f },
                modifier = Modifier.fillMaxWidth(), color = if (t.state == "interrupted") Nc.Red else Nc.White, trackColor = Nc.Line,
            )
            Text(
                (if (t.outgoing) tr("Envoi") else tr("Réception")) + " · " +
                    tr("{fait} sur {total}", "fait" to bytes(t.done), "total" to bytes(t.total)) +
                    (if (t.state == "running" && t.speedBps > 0) ", ${bytes(t.speedBps)}/s" + (t.etaS?.let { ", " + tr("reste {n} s", "n" to it) } ?: "") else "") +
                    ". " + stateLabel(t.state),
                color = Nc.Muted, style = MaterialTheme.typography.bodyMedium,
            )
            t.error?.let { Text(it, color = Nc.Red) }
            if (t.state !in FINISHED) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (t.state == "running") Secondary(tr("Pause"), modifier = Modifier.weight(1f)) { Core.call { Core.node.pauseTransfer(t.id) } }
                    if (t.state == "paused") Secondary(tr("Reprendre"), modifier = Modifier.weight(1f)) { Core.call { Core.node.resumeTransfer(t.id) } }
                    Secondary(tr("Annuler"), danger = true, modifier = Modifier.weight(1f)) { Core.call { Core.node.cancelTransfer(t.id) } }
                }
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Secondary(tr("Voir les fichiers reçus"), modifier = Modifier.weight(1f)) {
            runCatching { ctx.startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
        }
        if (transfers.values.any { it.state in FINISHED }) {
            TextButton({ Core.transfers.update { m -> m.filterValues { it.state !in FINISHED } } }, Modifier.heightIn(min = TOUCH)) { Text(tr("Effacer les terminés")) }
        }
    }
}
