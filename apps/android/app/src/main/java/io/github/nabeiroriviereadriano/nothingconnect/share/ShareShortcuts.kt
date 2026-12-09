package io.github.nabeiroriviereadriano.nothingconnect.share

import android.content.Context
import android.content.Intent
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import io.github.nabeiroriviereadriano.nothingconnect.R
import io.github.nabeiroriviereadriano.nothingconnect.core.PcDevice
import io.github.nabeiroriviereadriano.nothingconnect.core.tr
import io.github.nabeiroriviereadriano.nothingconnect.ui.MainActivity

/**
 * Partage direct : un raccourci par PC associé, proposé par Android en tête du menu
 * « Partager » (un appui de moins). Voir `res/xml/shortcuts.xml`.
 */
object ShareShortcuts {
    private const val CATEGORY = "io.github.nabeiroriviereadriano.nothingconnect.SHARE_TO_PC"
    private const val PREFIX = "pc:"
    @Volatile private var published: List<Pair<String, String>>? = null

    fun peerOf(shortcutId: String?): String? = shortcutId?.takeIf { it.startsWith(PREFIX) }?.removePrefix(PREFIX)

    /** Met à jour les raccourcis, seulement si la liste des PC (ou leurs noms) a changé. */
    fun publish(ctx: Context, pcs: List<PcDevice>) {
        val key = pcs.map { it.id to it.name }
        if (key == published) return
        published = key
        runCatching {
            val icon = IconCompat.createWithResource(ctx, R.mipmap.ic_launcher)
            val max = ShortcutManagerCompat.getMaxShortcutCountPerActivity(ctx).coerceAtLeast(1)
            val list = pcs.take(max).mapIndexed { i, pc ->
                ShortcutInfoCompat.Builder(ctx, PREFIX + pc.id)
                    .setShortLabel(pc.name)
                    .setLongLabel(tr("Envoyer à {nom}", "nom" to pc.name))
                    .setIcon(icon)
                    .setLongLived(true)
                    .setRank(i)
                    .setCategories(setOf(CATEGORY))
                    .setIntent(Intent(ctx, MainActivity::class.java).setAction(Intent.ACTION_VIEW))
                    .build()
            }
            ShortcutManagerCompat.setDynamicShortcuts(ctx, list)
            val keep = list.map { it.id }.toSet()
            val gone = ShortcutManagerCompat.getShortcuts(ctx, ShortcutManagerCompat.FLAG_MATCH_CACHED)
                .map { it.id }.filter { it.startsWith(PREFIX) && it !in keep }
            if (gone.isNotEmpty()) ShortcutManagerCompat.removeLongLivedShortcuts(ctx, gone)
        }.onFailure { published = null }
    }
}
