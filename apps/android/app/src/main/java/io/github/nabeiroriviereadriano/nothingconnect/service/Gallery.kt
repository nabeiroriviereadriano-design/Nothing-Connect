package io.github.nabeiroriviereadriano.nothingconnect.service

import io.github.nabeiroriviereadriano.nothingconnect.core.tr

import android.Manifest
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.util.Base64
import android.util.Log
import android.util.Size
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import io.github.nabeiroriviereadriano.nothingconnect.R
import io.github.nabeiroriviereadriano.nothingconnect.core.Core
import io.github.nabeiroriviereadriano.nothingconnect.core.Notifs
import io.github.nabeiroriviereadriano.nothingconnect.ui.GalleryConsentActivity
import io.github.nabeiroriviereadriano.nothingconnect.ui.sendUris
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.security.MessageDigest
import java.util.concurrent.Executors

/**
 * Galerie du téléphone vue depuis le PC (`gallery_*`).
 *
 * Le PC joint à chaque demande une clé qu'il ne peut lire qu'avec le mot de passe de sa page
 * Photos. Le téléphone ne répond qu'à une clé acceptée ici, une fois, par son propriétaire :
 * notification « … veut voir vos photos » → écran Autoriser / Refuser. Mot de passe réinitialisé
 * sur le PC = nouvelle clé = nouvel accord. L'accès se retire dans Réglages.
 */
object Gallery {
    private const val TAG = "NcGallery"
    /** Un message de contrôle est limité à 64 Ko : morceaux de base64 bien en dessous. */
    private const val CHUNK = 48_000
    private const val PAGE_BYTES = 48_000
    private val exec = Executors.newSingleThreadExecutor()
    private val lastAsk = HashMap<String, Long>()

    private val FILES: Uri = MediaStore.Files.getContentUri("external")
    private const val IMAGE = MediaStore.Files.FileColumns.MEDIA_TYPE_IMAGE
    private const val VIDEO = MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO

    /** Traite un message `gallery_*` ; `false` pour tout autre message. */
    fun handle(ctx: Context, peer: String, msg: JSONObject): Boolean {
        val t = msg.optString("t")
        if (t !in setOf("gallery_list", "gallery_get", "gallery_fetch")) return false
        val key = msg.optString("key")
        when {
            key.isEmpty() -> {}
            !accepted(peer, key) -> {
                ask(ctx, peer, key)
                status(peer, "pending")
            }
            !permitted(ctx) -> {
                ask(ctx, peer, key)
                status(peer, "no_permission")
            }
            else -> exec.execute {
                try {
                    when (t) {
                        "gallery_list" -> list(ctx, peer, msg)
                        "gallery_get" -> get(ctx, peer, msg)
                        "gallery_fetch" -> fetch(ctx, peer, msg)
                    }
                } catch (e: Exception) {
                    Log.w(TAG, "$t : ${e.message}")
                }
            }
        }
        return true
    }

    fun status(peer: String, state: String) {
        Core.send(peer, JSONObject().put("t", "gallery_status").put("state", state))
    }

    private fun accepted(peer: String, key: String): Boolean {
        val saved = Core.prefs.galleryKey(peer) ?: return false
        return MessageDigest.isEqual(saved.toByteArray(), key.toByteArray())
    }

    /** Autorisations Android permettant de lire photos et vidéos (même partielles). */
    fun permissions(): Array<String> = when {
        Build.VERSION.SDK_INT >= 34 -> arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)
        Build.VERSION.SDK_INT >= 33 -> arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO)
        else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
    }

    fun permitted(ctx: Context): Boolean = permissions().any {
        ContextCompat.checkSelfPermission(ctx, it) == PackageManager.PERMISSION_GRANTED
    }

    private fun notifId(peer: String) = 4000 + (peer.hashCode() and 0xfff)

    /** Demande l'accord par une notification (une seule fois toutes les 5 s par PC). */
    private fun ask(ctx: Context, peer: String, key: String) {
        val now = System.currentTimeMillis()
        synchronized(lastAsk) {
            if (now - (lastAsk[peer] ?: 0L) < 5_000) return
            lastAsk[peer] = now
        }
        val name = Core.devices.value.firstOrNull { it.id == peer }?.name ?: tr("Votre PC")
        val intent = Intent(ctx, GalleryConsentActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra(GalleryConsentActivity.EXTRA_PEER, peer)
            .putExtra(GalleryConsentActivity.EXTRA_KEY, key)
            .putExtra(GalleryConsentActivity.EXTRA_NAME, name)
        val pi = PendingIntent.getActivity(ctx, notifId(peer), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(ctx, Notifs.CH_INCOMING)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(tr("{pc} veut voir vos photos", "pc" to name))
            .setContentText(tr("Touchez pour autoriser ou refuser l'accès à la galerie depuis ce PC."))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_RECOMMENDATION)
            .setOnlyAlertOnce(true)
            .setAutoCancel(true)
            .setContentIntent(pi)
            .build()
        runCatching { ctx.getSystemService(NotificationManager::class.java).notify(notifId(peer), n) }
    }

    fun clearAsk(ctx: Context, peer: String) {
        ctx.getSystemService(NotificationManager::class.java).cancel(notifId(peer))
    }

    private fun mediaSelection(videos: Boolean?): String = when (videos) {
        null -> "${MediaStore.Files.FileColumns.MEDIA_TYPE} IN ($IMAGE, $VIDEO)"
        true -> "${MediaStore.Files.FileColumns.MEDIA_TYPE} = $VIDEO"
        false -> "${MediaStore.Files.FileColumns.MEDIA_TYPE} = $IMAGE"
    }

    private fun query(cr: ContentResolver, projection: Array<String>, selection: String, args: Array<String>?, limit: Int?, offset: Int?) =
        cr.query(FILES, projection, Bundle().apply {
            putString(ContentResolver.QUERY_ARG_SQL_SELECTION, selection)
            args?.let { putStringArray(ContentResolver.QUERY_ARG_SQL_SELECTION_ARGS, it) }
            putString(ContentResolver.QUERY_ARG_SQL_SORT_ORDER, "${MediaStore.MediaColumns.DATE_TAKEN} DESC, ${MediaStore.MediaColumns.DATE_ADDED} DESC")
            limit?.let { putInt(ContentResolver.QUERY_ARG_LIMIT, it) }
            offset?.let { putInt(ContentResolver.QUERY_ARG_OFFSET, it) }
        }, null)

    private fun list(ctx: Context, peer: String, msg: JSONObject) {
        val cr = ctx.contentResolver
        val id = msg.getInt("id")
        val offset = msg.optInt("offset", 0).coerceAtLeast(0)
        val limit = msg.optInt("limit", 120).coerceIn(1, 200)
        val videos = if (msg.isNull("videos") || !msg.has("videos")) null else msg.getBoolean("videos")
        val album = msg.optString("album").takeIf { msg.has("album") && !msg.isNull("album") && it.isNotEmpty() }
        var selection = mediaSelection(videos)
        val args = album?.let {
            selection += " AND ${MediaStore.MediaColumns.BUCKET_ID} = ?"
            arrayOf(it)
        }
        val total = query(cr, arrayOf(MediaStore.MediaColumns._ID), selection, args, null, null)?.use { it.count } ?: 0

        val proj = arrayOf(
            MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DISPLAY_NAME, MediaStore.MediaColumns.MIME_TYPE,
            MediaStore.MediaColumns.WIDTH, MediaStore.MediaColumns.HEIGHT, MediaStore.MediaColumns.SIZE,
            MediaStore.MediaColumns.DATE_TAKEN, MediaStore.MediaColumns.DATE_ADDED, MediaStore.Files.FileColumns.MEDIA_TYPE,
            MediaStore.MediaColumns.DURATION, MediaStore.MediaColumns.ORIENTATION,
        )
        val items = JSONArray()
        query(cr, proj, selection, args, limit, offset)?.use { c ->
            // Certaines versions ignorent la limite : on saute alors à `offset` à la main.
            if (c.count > limit) c.moveToPosition(offset - 1)
            var n = 0
            while (n++ < limit && c.moveToNext()) {
                val video = c.getInt(8) == VIDEO
                val rotated = c.getInt(10) % 180 != 0
                val w = c.getInt(3)
                val h = c.getInt(4)
                val taken = c.getLong(6).takeIf { it > 0 } ?: (c.getLong(7) * 1000)
                items.put(JSONObject()
                    .put("mid", (if (video) "v" else "i") + c.getLong(0))
                    .put("name", c.getString(1) ?: "media")
                    .put("mime", c.getString(2) ?: if (video) "video/*" else "image/*")
                    .put("width", if (rotated) h else w)
                    .put("height", if (rotated) w else h)
                    .put("size", c.getLong(5))
                    .put("taken_ms", taken)
                    .put("video", video)
                    .apply { if (video && !c.isNull(9)) put("duration_ms", c.getLong(9)) })
            }
        }
        // Albums : seulement avec la première page.
        val albums = JSONArray()
        if (offset == 0) {
            val counts = LinkedHashMap<String, Pair<String, Int>>()
            query(cr, arrayOf(MediaStore.MediaColumns.BUCKET_ID, MediaStore.MediaColumns.BUCKET_DISPLAY_NAME), mediaSelection(videos), null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    val b = c.getString(0) ?: continue
                    val prev = counts[b]
                    counts[b] = (prev?.first ?: (c.getString(1) ?: "—")) to ((prev?.second ?: 0) + 1)
                }
            }
            counts.entries.sortedByDescending { it.value.second }.take(100).forEach { (b, v) ->
                albums.put(JSONObject().put("id", b).put("name", v.first).put("count", v.second))
            }
        }
        // Découpe en messages < 64 Ko (mêmes `id`, le PC les met bout à bout).
        var part = JSONArray()
        var bytes = 0
        var first = true
        fun flush() {
            Core.send(peer, JSONObject().put("t", "gallery_page").put("id", id).put("offset", offset).put("total", total)
                .put("items", part).put("albums", if (first) albums else JSONArray()))
            first = false
            part = JSONArray()
            bytes = 0
        }
        for (i in 0 until items.length()) {
            val o = items.getJSONObject(i)
            val n = o.toString().length
            if (bytes + n > PAGE_BYTES && part.length() > 0) flush()
            part.put(o)
            bytes += n
        }
        flush()
    }

    private fun uriOf(mid: String): Uri? {
        val n = mid.drop(1).toLongOrNull() ?: return null
        return when (mid.firstOrNull()) {
            'i' -> ContentUris.withAppendedId(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, n)
            'v' -> ContentUris.withAppendedId(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, n)
            else -> null
        }
    }

    /** Image réduite (côté le plus long ≤ `size`), orientation appliquée. */
    private fun render(ctx: Context, mid: String, size: Int): Bitmap? {
        val uri = uriOf(mid) ?: return null
        val cr = ctx.contentResolver
        val bmp = if (mid[0] == 'i' && size > 512) {
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(cr, uri)) { dec, info, _ ->
                dec.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                val s = info.size
                val scale = minOf(1f, size.toFloat() / maxOf(s.width, s.height))
                dec.setTargetSize(maxOf(1, (s.width * scale).toInt()), maxOf(1, (s.height * scale).toInt()))
            }
        } else {
            cr.loadThumbnail(uri, Size(size, size), null)
        }
        return if (bmp.config == Bitmap.Config.HARDWARE) bmp.copy(Bitmap.Config.ARGB_8888, false) else bmp
    }

    private fun get(ctx: Context, peer: String, msg: JSONObject) {
        val id = msg.getInt("id")
        val size = msg.optInt("size", 320).coerceIn(64, 2048)
        val mids = msg.optJSONArray("mids") ?: return
        for (i in 0 until minOf(mids.length(), 60)) {
            val mid = mids.getString(i)
            val b64 = runCatching {
                val bmp = render(ctx, mid, size) ?: return@runCatching ""
                val out = ByteArrayOutputStream()
                bmp.compress(Bitmap.CompressFormat.JPEG, if (size > 512) 85 else 75, out)
                bmp.recycle()
                Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
            }.getOrDefault("")
            if (b64.isEmpty()) {
                Core.send(peer, data(id, mid, 0, true, ""))
                continue
            }
            val parts = b64.chunked(CHUNK)
            parts.forEachIndexed { seq, s -> Core.send(peer, data(id, mid, seq, seq == parts.size - 1, s)) }
        }
    }

    private fun data(id: Int, mid: String, seq: Int, last: Boolean, s: String) =
        JSONObject().put("t", "gallery_data").put("id", id).put("mid", mid).put("seq", seq).put("last", last).put("data", s)

    /** Originaux : envoyés comme un partage habituel (le PC les accepte sans question). */
    private fun fetch(ctx: Context, peer: String, msg: JSONObject) {
        val mids = msg.optJSONArray("mids") ?: return
        val uris = (0 until minOf(mids.length(), 500)).mapNotNull { uriOf(mids.getString(it)) }
        if (uris.isNotEmpty()) sendUris(ctx, peer, uris)
    }
}
