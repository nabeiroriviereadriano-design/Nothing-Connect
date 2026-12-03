package io.github.nabeiroriviereadriano.nothingconnect.service

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import io.github.nabeiroriviereadriano.nothingconnect.BuildConfig
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.stream.ControlService
import io.github.nabeiroriviereadriano.nothingconnect.stream.DisplayActivity
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Rapport de diagnostic demandé par le PC (`diag_request`) : versions, autorisations, liaison,
 * décodeurs vidéo et journaux de l'application. Aucun contenu de notification ni clé.
 * Envoyé en morceaux (`diag_report`) : un message de contrôle est limité à 64 Ko.
 */
object Diagnostic {
    private const val CHUNK = 8_000
    private const val MAX_LINES = 2_500

    fun answer(ctx: Context, peer: String, id: Int) {
        Thread {
            val text = runCatching { build(ctx) }.getOrElse { "Rapport impossible : $it\n" }
            val parts = text.chunked(CHUNK).ifEmpty { listOf("") }
            parts.forEachIndexed { i, part ->
                Core.send(
                    peer,
                    JSONObject().put("t", "diag_report").put("id", id).put("seq", i)
                        .put("last", i == parts.size - 1).put("text", part),
                )
                // La file des messages de contrôle est courte : on laisse le temps de l'écrire.
                Thread.sleep(15)
            }
        }.apply { name = "nc-diagnostic"; isDaemon = true }.start()
    }

    private fun build(ctx: Context): String = buildString {
        val now = SimpleDateFormat("dd/MM/yyyy HH:mm:ss", Locale.FRANCE).format(Date())
        appendLine("NOTHING CONNECT Android ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE}) — $now")
        appendLine("Téléphone : ${Build.MANUFACTURER} ${Build.MODEL} (${Build.DEVICE}), Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
        val pm = ctx.getSystemService(PowerManager::class.java)
        appendLine()
        appendLine("Autorisations :")
        appendLine("- notifications de l'appli : ${yes(NotificationManagerCompat.from(ctx).areNotificationsEnabled())}")
        appendLine("- accès aux notifications : ${yes(NotificationManagerCompat.getEnabledListenerPackages(ctx).contains(ctx.packageName))}")
        appendLine("- sans restriction de batterie : ${yes(pm.isIgnoringBatteryOptimizations(ctx.packageName))}")
        appendLine("- contrôle (accessibilité) : ${yes(ControlService.instance != null)}")
        if (Build.VERSION.SDK_INT >= 31) {
            appendLine("- Bluetooth à proximité : ${yes(granted(ctx, Manifest.permission.BLUETOOTH_SCAN))}")
        }
        appendLine("- micro : ${yes(granted(ctx, Manifest.permission.RECORD_AUDIO))}")
        appendLine()
        appendLine("Service de connexion : ${if (Core.prefs.serviceEnabled) "activé" else "désactivé"}")
        val pcs = Core.devices.value
        appendLine("PC associés : ${pcs.size}")
        pcs.forEach { pc ->
            val link = Core.connected.value[pc.id]
            appendLine("- ${pc.name} : ${link ?: "non connecté"}, capacités ${pc.capabilities.sorted().joinToString(",")}")
        }
        val battery = ctx.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val plugged = battery?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0
        appendLine("Câble : ${when (plugged) { BatteryManager.BATTERY_PLUGGED_USB -> "USB"; BatteryManager.BATTERY_PLUGGED_AC -> "chargeur"; 0 -> "débranché"; else -> "autre ($plugged)" }}")
        val adb = Settings.Global.getInt(ctx.contentResolver, Settings.Global.ADB_ENABLED, 0) == 1
        appendLine("Débogage USB : ${yes(adb)}")
        appendLine()
        appendLine("Écran : fréquence max ${DisplayActivity.maxRefreshRate(ctx)} Hz, ${ctx.resources.displayMetrics.widthPixels}×${ctx.resources.displayMetrics.heightPixels}")
        appendLine("Décodeurs H.264 :")
        MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos
            .filter { !it.isEncoder && it.supportedTypes.any { t -> t.equals("video/avc", true) } }
            .forEach { c ->
                val caps = c.getCapabilitiesForType("video/avc")
                val low = caps.isFeatureSupported(MediaCodecInfo.CodecCapabilities.FEATURE_LowLatency)
                val hw = if (Build.VERSION.SDK_INT >= 29) (if (c.isHardwareAccelerated) "matériel" else "logiciel") else "?"
                appendLine("- ${c.name} ($hw${if (low) ", faible latence" else ""})")
            }
        appendLine()
        appendLine("Journal de l'application (${MAX_LINES} dernières lignes) :")
        append(logcat())
    }

    private fun logcat(): String = runCatching {
        val p = ProcessBuilder(
            "logcat", "-d", "-v", "time", "-t", MAX_LINES.toString(), "--pid=${android.os.Process.myPid()}",
        ).redirectErrorStream(true).start()
        val out = p.inputStream.bufferedReader().readText()
        p.waitFor()
        out
    }.getOrElse { "indisponible : $it\n" }

    private fun granted(ctx: Context, perm: String) =
        ContextCompat.checkSelfPermission(ctx, perm) == PackageManager.PERMISSION_GRANTED

    private fun yes(b: Boolean) = if (b) "oui" else "non"
}
