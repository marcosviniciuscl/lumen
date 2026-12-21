package app.lumen.remote

import android.graphics.BitmapFactory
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

private val imageHttp = OkHttpClient()
private val imageCache = LruCache<String, ImageBitmap>(80)

fun mediaUrl(host: Host, file: String): String =
    "${host.base}/media/" + URLEncoder.encode(file, "UTF-8").replace("+", "%20")

/** Imagem da pasta de mídia do Lumen (miniaturas), com cache. */
@Composable
fun NetImage(url: String?, modifier: Modifier = Modifier, scale: ContentScale = ContentScale.Crop) {
    val img by produceState(url?.let { imageCache.get(it) }, url) {
        if (url == null || value != null) return@produceState
        value = withContext(Dispatchers.IO) {
            runCatching {
                imageHttp.newCall(Request.Builder().url(url).build()).execute().use { r ->
                    val bytes = r.body?.bytes() ?: return@use null
                    // Miniaturas são pequenas; fotos grandes são reduzidas.
                    val opts = BitmapFactory.Options().apply { inSampleSize = if (bytes.size > 1_500_000) 4 else 1 }
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)?.asImageBitmap()
                }
            }.getOrNull()?.also { imageCache.put(url, it) }
        }
    }
    img?.let { Image(it, null, modifier, contentScale = scale) } ?: Box(modifier.background(C.s3))
}

/** Miniatura do que está no telão (texto por cima da mídia, aviso, modos). */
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
        s.alert?.let { a ->
            Row(
                Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(Color.Black.copy(alpha = 0.65f)).padding(6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("AVISO", color = Color(0xFF1A1200), fontSize = 9.sp, fontWeight = FontWeight.ExtraBold,
                    modifier = Modifier.clip(RoundedCornerShape(99.dp)).background(C.warn).padding(horizontal = 6.dp, vertical = 1.dp))
                Text(a.text, color = Color.White, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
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
