package io.github.nabeiroriviereadriano.nothingconnect.ui

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.service.Gallery

/**
 * « Votre PC veut voir vos photos » : accord du propriétaire du téléphone, puis autorisation
 * Android « Photos et vidéos ». Ouvert depuis la notification.
 */
class GalleryConsentActivity : ComponentActivity() {
    private lateinit var peer: String
    private lateinit var key: String
    private var blocked by mutableStateOf(false)

    private val perms = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        if (Gallery.permitted(this)) done() else {
            blocked = true
            Gallery.status(peer, "no_permission")
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        peer = intent.getStringExtra(EXTRA_PEER) ?: return finish()
        key = intent.getStringExtra(EXTRA_KEY) ?: return finish()
        val name = intent.getStringExtra(EXTRA_NAME) ?: tr("Votre PC")
        Gallery.clearAsk(this, peer)
        setContent {
            NcTheme {
                Column(
                    Modifier.fillMaxSize().background(Nc.Black).safeDrawingPadding().padding(24.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    Spacer(Modifier.weight(1f))
                    DotIcon("image", 40.dp, color = Nc.Red)
                    Text(tr("Autoriser {pc} à voir vos photos ?", "pc" to name), style = MaterialTheme.typography.headlineMedium)
                    Text(
                        tr("Le PC pourra afficher vos photos et vidéos et télécharger celles que vous choisirez. Sur le PC, la page Photos est protégée par un mot de passe et un bouton panique. Vous pourrez retirer cet accès dans Réglages."),
                        color = Nc.Muted,
                    )
                    if (blocked) {
                        Text(
                            tr("Android n'a pas donné l'accès aux photos. Ouvrez les réglages de l'appli › Autorisations › Photos et vidéos."),
                            color = Nc.Red,
                        )
                        Secondary(tr("Ouvrir les réglages de l'appli"), modifier = Modifier.fillMaxWidth()) {
                            startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
                        }
                    }
                    Spacer(Modifier.weight(1f))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Secondary(tr("Refuser"), modifier = Modifier.weight(1f)) {
                            Gallery.status(peer, "denied")
                            finish()
                        }
                        Primary(tr("Autoriser"), modifier = Modifier.weight(1f)) {
                            if (Gallery.permitted(this@GalleryConsentActivity)) done() else perms.launch(Gallery.permissions())
                        }
                    }
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        // Retour des réglages Android avec l'autorisation accordée.
        if (blocked && Gallery.permitted(this)) done()
    }

    private fun done() {
        Core.prefs.setGalleryKey(peer, key)
        Gallery.status(peer, "ready")
        finish()
    }

    companion object {
        const val EXTRA_PEER = "peer"
        const val EXTRA_KEY = "key"
        const val EXTRA_NAME = "name"
    }
}
