package app.lumen.remote

import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.os.Build
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.net.URLEncoder
import java.nio.ByteBuffer

private val imageHttp = OkHttpClient()
private val imageCache = LruCache<String, ImageBitmap>(80)

fun mediaUrl(host: Host, file: String): String =
    "${host.base}/media/" + URLEncoder.encode(file, "UTF-8").replace("+", "%20")

/** Abre a imagem em pé (foto de celular vem deitada, com a posição certa anotada). */
private fun decodeUpright(bytes: ByteArray): ImageBitmap? {
    // Miniaturas são pequenas; fotos grandes são reduzidas.
    val sample = if (bytes.size > 1_500_000) 4 else 1
    if (Build.VERSION.SDK_INT >= 28) {
        return ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { d, _, _ -> d.setTargetSampleSize(sample) }.asImageBitmap()
    }
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })?.asImageBitmap()
}

/** Imagem da pasta de mídia do Lumen, com cache; `null` enquanto carrega. */
@Composable
fun netImage(url: String?): ImageBitmap? {
    val img by produceState(url?.let { imageCache.get(it) }, url) {
        if (url == null || value != null) return@produceState
        value = withContext(Dispatchers.IO) {
            runCatching {
                imageHttp.newCall(Request.Builder().url(url).build()).execute().use { r ->
                    val bytes = r.body?.bytes() ?: return@use null
                    decodeUpright(bytes)
                }
            }.getOrNull()?.also { imageCache.put(url, it) }
        }
    }
    return img
}

/** A imagem da mídia (miniaturas) já na tela. */
@Composable
fun NetImage(url: String?, modifier: Modifier = Modifier, scale: ContentScale = ContentScale.Crop) {
    netImage(url)?.let { Image(it, null, modifier, contentScale = scale) } ?: Box(modifier.background(C.s3))
}

/** Miniatura do que está no telão (texto por cima da mídia, modos). */
@Composable
fun StagePreview(host: Host, s: LiveState, style: SlideStyle, modifier: Modifier = Modifier) {
    val visual = s.liveMedia?.takeIf { it.kind != "audio" }
    val showMedia = visual != null && (s.mode == "normal" || s.mode == "clear")
    val text = s.liveSlide?.text?.takeIf { s.mode == "normal" && it.isNotBlank() }
    Box(
        modifier
            .fillMaxWidth()
            .aspectRatio(16f / 9f)
            .clip(RoundedCornerShape(20.dp))
            .background(Color.Black)
            .border(2.dp, C.live, RoundedCornerShape(20.dp)),
        contentAlignment = Alignment.Center,
    ) {
        val slideImage = s.liveSlide?.image?.takeIf { s.mode == "normal" }
        if (slideImage != null) NetImage(mediaUrl(host, slideImage), Modifier.fillMaxSize(), ContentScale.Fit)
        if (showMedia && visual != null) {
            val thumb = if (visual.kind == "image") visual.file else visual.thumb
            NetImage(thumb?.let { mediaUrl(host, it) }, Modifier.fillMaxSize(), ContentScale.Fit)
            if (text != null) Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.38f)))
        }
        when (s.mode) {
            "black" -> Label("Tela preta")
            "logo" -> Label("Logo")
            "background" -> Label("Só papel de parede")
            else -> if (text != null) {
                BoxWithConstraints(Modifier.fillMaxSize().padding(horizontal = 18.dp, vertical = 10.dp), contentAlignment = Alignment.Center) {
                    val lines = text.lines().size.coerceAtLeast(1)
                    val longest = text.lines().maxOf { it.length }.coerceAtLeast(10)
                    val byWidth = maxWidth.value / (longest * 0.55f)
                    val byHeight = maxHeight.value / (lines * 1.3f)
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            text,
                            color = Color.White,
                            fontWeight = FontWeight.ExtraBold,
                            textAlign = TextAlign.Center,
                            fontSize = minOf(byWidth, byHeight, 26f).coerceAtLeast(9f).sp,
                            lineHeight = (minOf(byWidth, byHeight, 26f).coerceAtLeast(9f) * 1.2f).sp,
                        )
                        s.liveSlide?.visibleFooter(style)?.let {
                            Text(it, color = Color.White.copy(alpha = 0.75f), fontSize = 10.sp, modifier = Modifier.padding(top = 6.dp))
                        }
                    }
                }
            } else if (!showMedia) Label("Papel de parede")
        }
    }
}

@Composable
private fun Label(t: String) = Text(t, color = C.dim, fontSize = 13.sp)

fun fmtTime(ms: Long): String {
    val s = maxOf(0, ms / 1000)
    val h = s / 3600
    val m = (s / 60) % 60
    val sec = s % 60
    return if (h > 0) "%d:%02d:%02d".format(h, m, sec) else "%d:%02d".format(m, sec)
}

fun clockDur(ms: Long): String {
    val s = maxOf(0, ms / 1000)
    val h = s / 3600
    val m = (s / 60) % 60
    val sec = s % 60
    return if (h > 0) "%d:%02d:%02d".format(h, m, sec) else "%02d:%02d".format(m, sec)
}
