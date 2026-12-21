package app.lumen.remote

import android.Manifest
import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.util.LruCache
import android.util.Size
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Foto, vídeo ou música guardada neste celular. */
data class PhoneMedia(
    val uri: Uri,
    /** "image", "video" ou "audio" (o mesmo nome do Lumen). */
    val kind: String,
    /** Nome do arquivo, com extensão. */
    val name: String,
    val size: Long,
    val durationMs: Long = 0,
    val width: Int = 0,
    val height: Int = 0,
) {
    /** Como o computador reconhece o arquivo (nome + tamanho). */
    val key get() = "$name|$size"
}

/** Abas da galeria do celular. */
enum class PhoneKind(val kind: String, val label: String) {
    Images("image", "Fotos"),
    Videos("video", "Vídeos"),
    Audios("audio", "Músicas"),
}

/** Permissões para ler a galeria (mudaram no Android 13 e 14). */
fun galleryPermissions(kind: PhoneKind): Array<String> = when {
    Build.VERSION.SDK_INT >= 34 && kind != PhoneKind.Audios -> arrayOf(
        if (kind == PhoneKind.Images) Manifest.permission.READ_MEDIA_IMAGES else Manifest.permission.READ_MEDIA_VIDEO,
        Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED,
    )
    Build.VERSION.SDK_INT >= 33 -> arrayOf(
        when (kind) {
            PhoneKind.Images -> Manifest.permission.READ_MEDIA_IMAGES
            PhoneKind.Videos -> Manifest.permission.READ_MEDIA_VIDEO
            PhoneKind.Audios -> Manifest.permission.READ_MEDIA_AUDIO
        },
    )
    else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
}

/**
 * Pode ler a galeria? No Android 14 a pessoa pode liberar só algumas fotos:
 * conta como sim (aparecem só as liberadas).
 */
fun canReadGallery(c: Context, kind: PhoneKind): Boolean =
    galleryPermissions(kind).any { ContextCompat.checkSelfPermission(c, it) == PackageManager.PERMISSION_GRANTED }

/** Liberou só algumas fotos/vídeos (Android 14): mostra o botão de escolher mais. */
fun partialGallery(c: Context, kind: PhoneKind): Boolean {
    if (Build.VERSION.SDK_INT < 34 || kind == PhoneKind.Audios) return false
    val full = galleryPermissions(kind)[0]
    return ContextCompat.checkSelfPermission(c, full) != PackageManager.PERMISSION_GRANTED &&
        ContextCompat.checkSelfPermission(c, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) == PackageManager.PERMISSION_GRANTED
}

/** Os mais novos primeiro (até `limit`). */
suspend fun loadPhoneMedia(resolver: ContentResolver, kind: PhoneKind, limit: Int = 400): List<PhoneMedia> =
    withContext(Dispatchers.IO) {
        val base = when (kind) {
            PhoneKind.Images -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI
            PhoneKind.Videos -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI
            PhoneKind.Audios -> MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
        }
        val cols = buildList {
            add(MediaStore.MediaColumns._ID)
            add(MediaStore.MediaColumns.DISPLAY_NAME)
            add(MediaStore.MediaColumns.SIZE)
            add(MediaStore.MediaColumns.MIME_TYPE)
            if (kind != PhoneKind.Images) add(MediaStore.MediaColumns.DURATION)
            if (kind != PhoneKind.Audios) {
                add(MediaStore.MediaColumns.WIDTH)
                add(MediaStore.MediaColumns.HEIGHT)
            }
        }.toTypedArray()
        // Áudio: só músicas (sem toques e gravações de chamada).
        val where = if (kind == PhoneKind.Audios) "${MediaStore.Audio.Media.IS_MUSIC} != 0" else null
        val out = ArrayList<PhoneMedia>()
        runCatching {
            resolver.query(base, cols, where, null, "${MediaStore.MediaColumns.DATE_ADDED} DESC")?.use { c ->
                val id = c.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
                val nm = c.getColumnIndexOrThrow(MediaStore.MediaColumns.DISPLAY_NAME)
                val sz = c.getColumnIndexOrThrow(MediaStore.MediaColumns.SIZE)
                val mime = c.getColumnIndexOrThrow(MediaStore.MediaColumns.MIME_TYPE)
                val dur = c.getColumnIndex(MediaStore.MediaColumns.DURATION)
                val w = c.getColumnIndex(MediaStore.MediaColumns.WIDTH)
                val h = c.getColumnIndex(MediaStore.MediaColumns.HEIGHT)
                while (c.moveToNext() && out.size < limit) {
                    var name = c.getString(nm) ?: continue
                    val size = c.getLong(sz)
                    if (size <= 0) continue
                    // Sem extensão: o Lumen decide o tipo pela extensão.
                    if (!name.contains('.')) {
                        val ext = c.getString(mime)?.let { android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(it) }
                        name = "$name.${ext ?: kind.kind}"
                    }
                    out += PhoneMedia(
                        uri = ContentUris.withAppendedId(base, c.getLong(id)),
                        kind = kind.kind,
                        name = name,
                        size = size,
                        durationMs = if (dur >= 0) c.getLong(dur) else 0,
                        width = if (w >= 0) c.getInt(w) else 0,
                        height = if (h >= 0) c.getInt(h) else 0,
                    )
                }
            }
        }
        out
    }

private val thumbCache = LruCache<Uri, ImageBitmap>(120)

private fun loadThumb(resolver: ContentResolver, m: PhoneMedia, px: Int): Bitmap? = runCatching {
    if (Build.VERSION.SDK_INT >= 29) return@runCatching resolver.loadThumbnail(m.uri, Size(px, px), null)
    when (m.kind) {
        "image" -> {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            resolver.openInputStream(m.uri)?.use { BitmapFactory.decodeStream(it, null, bounds) }
            var sample = 1
            while (bounds.outWidth / (sample * 2) >= px && bounds.outHeight / (sample * 2) >= px) sample *= 2
            resolver.openInputStream(m.uri)?.use { BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply { inSampleSize = sample }) }
        }
        "video" -> {
            resolver.openFileDescriptor(m.uri, "r")?.use { fd ->
                val r = MediaMetadataRetriever()
                try {
                    r.setDataSource(fd.fileDescriptor)
                    r.getFrameAtTime(1_000_000)?.let { Bitmap.createScaledBitmap(it, px, px * it.height / maxOf(1, it.width), true) }
                } finally {
                    r.release()
                }
            }
        }
        else -> null
    }
}.getOrNull()

/** Miniatura de um arquivo do celular (gerada pelo Android, guardada em memória). */
@Composable
fun PhoneThumb(m: PhoneMedia, modifier: Modifier = Modifier, scale: ContentScale = ContentScale.Crop, px: Int = 320) {
    val resolver = LocalContext.current.contentResolver
    val img by produceState(thumbCache.get(m.uri), m.uri) {
        if (value != null || m.kind == "audio") return@produceState
        value = withContext(Dispatchers.IO) { loadThumb(resolver, m, px)?.asImageBitmap() }?.also { thumbCache.put(m.uri, it) }
    }
    img?.let { Image(it, null, modifier, contentScale = scale) } ?: Box(modifier.background(C.s3))
}
