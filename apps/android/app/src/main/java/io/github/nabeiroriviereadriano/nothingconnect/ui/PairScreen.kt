package io.github.nabeiroriviereadriano.nothingconnect.ui

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.content.Context
import android.net.wifi.WifiManager
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.core.PairingUi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import androidx.activity.result.contract.ActivityResultContracts
import io.github.nabeiroriviereadriano.nothingconnect.core.BleScan
import uniffi.nc_ffi.DiscoveredPc
import uniffi.nc_ffi.discoverPcs

/** Association : PC trouvés automatiquement sur le Wi-Fi + code, ou QR code, ou adresse manuelle. */
@Composable
fun PairScreen(onDone: () -> Unit, onCancel: (() -> Unit)?) {
    val ctx = LocalContext.current
    val state by Core.pairing.collectAsStateWithLifecycle()
    var found by remember { mutableStateOf<List<DiscoveredPc>>(emptyList()) }
    var searching by remember { mutableStateOf(true) }
    var chosen by remember { mutableStateOf<DiscoveredPc?>(null) }
    var manualAddr by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var round by remember { mutableStateOf(0) }
    val codeFocus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val canPair = code.length == 6 && (manualAddr.isEmpty() || manualAddr.contains(':'))
    fun pair() {
        if (!canPair) return
        keyboard?.hide()
        Core.pairing.value = PairingUi.Waiting
        Core.start()
        // Toutes les adresses du PC trouvé (plusieurs cartes réseau), sinon l'adresse
        // saisie ; le câble USB est essayé en dernier recours.
        val addrs = chosen?.addrs?.takeIf { it.isNotEmpty() } ?: listOf(manualAddr).filter { it.isNotEmpty() }
        Core.call { Core.node.pairWithAddrs(addrs, code, chosen?.fingerprint) }
            ?: run { Core.pairing.value = PairingUi.Failed(tr("Adresse ou code invalide")) }
    }

    val scan = androidx.activity.compose.rememberLauncherForActivityResult(ScanContract()) { r ->
        r.contents?.let { uri ->
            Core.pairing.value = PairingUi.Waiting
            Core.start()
            Core.call { Core.node.pairWithQr(uri) } ?: run { Core.pairing.value = PairingUi.Failed(tr("QR code non reconnu")) }
        }
    }

    var blePerm by remember { mutableStateOf(BleScan.permitted(ctx)) }
    val bleAsk = androidx.activity.compose.rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        blePerm = ok
        if (ok) round++
    }
    LaunchedEffect(round) {
        searching = true
        found = coroutineScope {
            val wifi = async(Dispatchers.IO) {
                val lock = (ctx.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager).createMulticastLock("nc-pair")
                lock.acquire()
                try { discoverPcs(2500u) } finally { lock.release() }
            }
            // Bluetooth LE : utile quand le Wi-Fi bloque la découverte (réseaux d'entreprise, hotspots).
            val ble = async { BleScan.scan(ctx, 3000) }
            val viaWifi = wifi.await()
            val extra = ble.await().filter { b -> viaWifi.none { it.fingerprint == b.fingerprint } }
                .map { DiscoveredPc(tr("PC trouvé en Bluetooth"), it.fingerprint, 0u, listOf(it.addr)) }
            viaWifi + extra
        }
        searching = false
        // Un seul PC trouvé : il est choisi d'office, il ne reste que le code à taper.
        if (found.size == 1 && chosen == null && manualAddr.isEmpty()) {
            chosen = found[0]
            manualAddr = found[0].addrs.firstOrNull() ?: ""
        }
    }
    LaunchedEffect(state) {
        if (state is PairingUi.Done) {
            Core.pairing.value = PairingUi.Idle
            onDone()
        }
    }

    Column(
        Modifier.fillMaxSize().systemBarsPadding().imePadding().verticalScroll(rememberScrollState()).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(Modifier.height(12.dp))
        Text(tr("Associer un PC"), style = MaterialTheme.typography.headlineMedium)
        Text(tr("Sur le PC, ouvrez NOTHING CONNECT et choisissez « Associer un téléphone ». Un code s'affiche."), color = Nc.Muted)

        when (val s = state) {
            PairingUi.Waiting -> Panel {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    CircularProgressIndicator(color = Nc.White, strokeWidth = 2.dp, modifier = Modifier.padding(4.dp))
                    Text(tr("Confirmez l'association sur le PC."))
                }
            }
            is PairingUi.Failed -> Panel {
                Text(tr("Association impossible"), style = MaterialTheme.typography.titleMedium, color = Nc.Red)
                Text(io.github.nabeiroriviereadriano.nothingconnect.core.trx(s.reason), color = Nc.Muted)
                TextButton({ Core.pairing.value = PairingUi.Idle }) { Text(tr("Réessayer")) }
            }
            else -> {}
        }

        if (state !is PairingUi.Waiting) {
            Primary(tr("Scanner le QR code"), modifier = Modifier.fillMaxWidth()) {
                scan.launch(ScanOptions().setPrompt(tr("Scannez le QR code affiché sur le PC")).setBeepEnabled(false).setOrientationLocked(false))
            }

            Text(tr("PC trouvés sur ce Wi-Fi"), style = MaterialTheme.typography.titleMedium)
            if (searching) Text(tr("Recherche…"), color = Nc.Muted)
            else if (found.isEmpty()) Text(tr("Aucun PC trouvé. Vérifiez que NOTHING CONNECT est ouvert sur le PC et que les deux appareils sont sur le même réseau."), color = Nc.Muted)
            found.forEach { pc ->
                Panel(Modifier.clip(RoundedCornerShape(24.dp)).clickable {
                    chosen = pc
                    manualAddr = pc.addrs.firstOrNull() ?: ""
                    runCatching { codeFocus.requestFocus() }
                }) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        StatusDot(chosen == pc)
                        Text(pc.name, style = MaterialTheme.typography.titleMedium)
                    }
                    Text(tr("Empreinte {empreinte}", "empreinte" to pc.fingerprint), color = Nc.Muted)
                }
            }
            if (!searching) TextButton({ chosen = null; manualAddr = ""; round++ }, Modifier.heightIn(min = TOUCH)) { Text(tr("Rechercher à nouveau")) }
            if (android.os.Build.VERSION.SDK_INT >= 31 && !blePerm) {
                TextButton({ bleAsk.launch(android.Manifest.permission.BLUETOOTH_SCAN) }) { Text(tr("Chercher aussi en Bluetooth")) }
            }

            OutlinedTextField(
                value = manualAddr, onValueChange = { manualAddr = it.trim(); chosen = null },
                label = { Text(tr("Adresse du PC (affichée sur le PC)")) }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
            )
            OutlinedTextField(
                value = code, onValueChange = { v -> code = v.filter { it.isDigit() }.take(6) },
                label = { Text(tr("Code à 6 chiffres")) }, singleLine = true, modifier = Modifier.fillMaxWidth().focusRequester(codeFocus),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword, imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { pair() }),
            )
            if (code.isNotEmpty()) DotText(code.padEnd(6, '-').chunked(3).joinToString(" "), dot = 6.dp)
            if (manualAddr.isEmpty() && chosen == null) {
                Text(tr("Sans adresse, l'association passe par le câble USB (débogage USB activé)."), color = Nc.Muted)
            }
            Primary(tr("Associer"), enabled = canPair, modifier = Modifier.fillMaxWidth()) { pair() }
        }
        onCancel?.let { Secondary(tr("Annuler"), modifier = Modifier.fillMaxWidth()) { it() } }
    }
}
