package io.github.nabeiroriviereadriano.nothingconnect.core

import android.content.Context

/** Préférences propres au téléphone (le reste est dans la base du cœur Rust). */
class Prefs(context: Context) {
    private val p = context.getSharedPreferences("nc_prefs", Context.MODE_PRIVATE)

    /** Langue de l'appli (`fr`, `en`, `es`, `de`, `it` ; vide = langue du téléphone). */
    var language: String
        get() = p.getString("language", "") ?: ""
        set(v) = p.edit().putString("language", v).apply()

    var serviceEnabled: Boolean
        get() = p.getBoolean("service_enabled", true)
        set(v) = p.edit().putBoolean("service_enabled", v).apply()

    var shareNotifications: Boolean
        get() = p.getBoolean("share_notifications", true)
        set(v) = p.edit().putBoolean("share_notifications", v).apply()

    /** Copier sur le téléphone le texte copié sur le PC (si le PC l'envoie). */
    var receiveClipboard: Boolean
        get() = p.getBoolean("receive_clipboard", true)
        set(v) = p.edit().putBoolean("receive_clipboard", v).apply()

    /** Clé d'accès à la galerie acceptée pour ce PC (null : aucun accès). */
    fun galleryKey(peer: String): String? = p.getString("gallery_$peer", null)

    fun setGalleryKey(peer: String, key: String?) {
        p.edit().apply { if (key == null) remove("gallery_$peer") else putString("gallery_$peer", key) }.apply()
    }

    /** Applications dont les notifications ne sont pas transmises. */
    fun isAppBlocked(pkg: String): Boolean = p.getStringSet("blocked_apps", DEFAULT_BLOCKED)!!.contains(pkg)

    fun setAppBlocked(pkg: String, blocked: Boolean) {
        val s = p.getStringSet("blocked_apps", DEFAULT_BLOCKED)!!.toMutableSet()
        if (blocked) s.add(pkg) else s.remove(pkg)
        p.edit().putStringSet("blocked_apps", s).apply()
    }

    companion object {
        /** Par défaut, rien n'est bloqué ; l'utilisateur choisit depuis le PC ou le téléphone. */
        val DEFAULT_BLOCKED: Set<String> = emptySet()
    }
}
