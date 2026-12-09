package io.github.nabeiroriviereadriano.nothingconnect.core

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONObject
import java.util.Locale

/**
 * Traductions. Le texte source est le français, écrit tel quel dans le code :
 * tr(texte, "nom" to x) avec ses variables {nom}. Le dictionnaire `strings.json` (dossier i18n/ du dépôt,
 * partagé avec l'application PC) donne l'anglais, l'espagnol, l'allemand et l'italien.
 * Vérification : `python3 scripts/i18n.py check`.
 */
object I18n {
    val SUPPORTED = listOf("fr", "en", "es", "de", "it")

    /** Langues proposées (code vide = langue du téléphone). */
    val LANGUAGES = listOf("" to "", "fr" to "Français", "en" to "English", "es" to "Español", "de" to "Deutsch", "it" to "Italiano")

    @Volatile private var dict: Map<String, Map<String, String>> = emptyMap()

    /** Langue affichée : état Compose, changer la langue redessine l'interface. */
    var lang by mutableStateOf("fr")
        private set

    fun init(ctx: Context, setting: String) {
        if (dict.isEmpty()) dict = runCatching { load(ctx) }.getOrDefault(emptyMap())
        apply(setting)
    }

    /** Réglage (vide = langue du téléphone) → langue prise en charge (anglais sinon). */
    fun apply(setting: String) {
        val want = setting.ifEmpty { Locale.getDefault().language }.lowercase().take(2)
        lang = if (want in SUPPORTED) want else "en"
    }

    /** Modèles avec variables (« Échec : {raison} »), pour les textes reçus à l'exécution. */
    private val patterns: List<Triple<String, List<String>, Regex>> by lazy {
        dict.keys.filter { it.contains(Regex("\\{\\w+\\}")) }.map { k ->
            val names = mutableListOf<String>()
            val src = k.split(Regex("(?=\\{\\w+\\})|(?<=\\})")).joinToString("") { part ->
                val m = Regex("^\\{(\\w+)\\}$").find(part)
                if (m != null) { names += m.groupValues[1]; "([\\s\\S]+?)" } else Regex.escape(part)
            }
            Triple(k, names, Regex("^$src$"))
        }
    }

    /** Texte reçu à l'exécution (message d'erreur du cœur, du PC) : traduit s'il est connu. */
    fun tx(text: String): String {
        val l = lang
        if (l == "fr") return text
        dict[text]?.get(l)?.let { return it }
        for ((k, names, re) in patterns) {
            val m = re.find(text) ?: continue
            var s = dict[k]?.get(l) ?: continue
            names.forEachIndexed { i, n -> s = s.replace("{$n}", tx(m.groupValues[i + 1])) }
            return s
        }
        return text
    }

    fun t(fr: String): String {
        val l = lang
        if (l == "fr") return fr
        return dict[fr]?.get(l) ?: fr
    }

    private fun load(ctx: Context): Map<String, Map<String, String>> {
        val json = JSONObject(ctx.assets.open("strings.json").bufferedReader().use { it.readText() })
        val out = HashMap<String, Map<String, String>>(json.length() * 2)
        for (key in json.keys()) {
            val tr = json.optJSONObject(key) ?: continue
            out[key] = buildMap { for (l in tr.keys()) put(l, tr.getString(l)) }
        }
        return out
    }
}

/** Texte français → langue choisie, avec variables `{nom}` : `tr("Envoyé à {nom}", "nom" to pc)`. */
fun tr(fr: String, vararg vars: Pair<String, Any?>): String {
    var s = I18n.t(fr)
    for ((k, v) in vars) s = s.replace("{$k}", v.toString())
    return s
}

/** Texte reçu à l'exécution (erreur du cœur…) : traduit s'il est dans le dictionnaire. */
fun trx(text: String): String = I18n.tx(text)

/**
 * Texte envoyé au PC (raison d'arrêt, erreur de commande) : reste en français, c'est le PC qui le
 * traduit dans sa langue à l'affichage. Le marqueur le fait entrer dans le dictionnaire.
 */
fun trPc(fr: String): String = fr
