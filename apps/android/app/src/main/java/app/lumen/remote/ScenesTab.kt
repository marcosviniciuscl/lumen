package app.lumen.remote

import android.graphics.BitmapFactory
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowRight
import androidx.compose.material.icons.outlined.DesktopWindows
import androidx.compose.material.icons.outlined.Videocam
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.encodeToJsonElement
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString

/** Aba Cenas (prancha 11l): No ar e Prévia de cada telão, câmeras e cenas. */
@Composable
fun ScenesTab(client: LumenClient, s: LiveState) {
    val outputs by client.outputs.collectAsStateWithLifecycle()
    val screens = outputs.filter { it.scenes }
    var picked by rememberSaveable { mutableStateOf("") }
    val out = screens.firstOrNull { it.id == picked } ?: screens.firstOrNull()
    var adjust by remember { mutableStateOf<SceneDef?>(null) }
    var bigCam by remember { mutableStateOf<Camera?>(null) }

    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            ScreenTitle("Cenas")
            if (out == null) {
                Text(
                    "Nenhum telão segue as cenas ainda. No computador, abra Cenas e toque em “Usar cenas neste telão”.",
                    color = C.mu, fontSize = 15.sp, modifier = Modifier.padding(20.dp),
                )
                return@Column
            }
            val bus = s.bus(out.id)
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                screens.forEach { o ->
                    val on = o.id == out.id
                    Row(
                        Modifier.clip(RoundedCornerShape(16.dp)).background(if (on) C.s2 else C.s1)
                            .then(if (on) Modifier.border(2.dp, C.pr, RoundedCornerShape(16.dp)) else Modifier)
                            .clickable { picked = o.id }.padding(horizontal = 18.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(Modifier.size(9.dp).clip(CircleShape).background(if (o.role == "presentation" && o.network) C.live else C.ok))
                        Text(o.name, fontSize = 16.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Normal, modifier = Modifier.padding(start = 8.dp), color = if (on) C.tx else C.mu)
                    }
                }
            }
            Row(Modifier.padding(16.dp, 18.dp, 16.dp, 0.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SectionLabel("No ar", color = C.live)
                    SceneThumb(client, s, s.scene(bus.program), Modifier.border(3.dp, C.live, RoundedCornerShape(14.dp)), live = true)
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SectionLabel("Prévia", color = C.prL)
                    SceneThumb(client, s, s.scene(bus.preview), Modifier.border(3.dp, C.pr, RoundedCornerShape(14.dp)), live = true)
                }
            }

            if (s.cameras.isNotEmpty()) {
                Row(Modifier.padding(16.dp, 22.dp, 16.dp, 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    SectionLabel("Câmeras ao vivo", modifier = Modifier.weight(1f))
                    Text("toque para ver grande", color = C.dim, fontSize = 13.sp)
                }
                val onAir = s.scene(bus.program)?.layers.orEmpty().filter { it.visible && it.type == "camera" }
                    .mapNotNull { s.sceneSet.cameraOf(it) }
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    s.cameras.forEach { c ->
                        val air = c.id in onAir
                        Column(Modifier.width(150.dp).clickable { bigCam = c }) {
                            CameraThumb(
                                client, c.id,
                                Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(12.dp))
                                    .then(if (air) Modifier.border(2.dp, C.live, RoundedCornerShape(12.dp)) else Modifier),
                            )
                            Row(Modifier.padding(top = 6.dp)) {
                                Text(c.name, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                                if (air) Text("no ar", color = C.live, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }
            }

            SectionLabel("Cenas", modifier = Modifier.padding(16.dp, 22.dp, 16.dp, 8.dp))
            Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                s.sceneSet.scenes.withIndex().chunked(2).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        row.forEach { (i, sc) ->
                            SceneCard(
                                client, s, sc, i + 1, program = bus.program == sc.id, preview = bus.preview == sc.id,
                                modifier = Modifier.weight(1f),
                                onTap = { client.send(cmd("scene_preview", "output" to out.id, "scene" to sc.id)) },
                                onDouble = { client.send(cmd("scene_program", "output" to out.id, "scene" to sc.id)) },
                                onLong = { adjust = sc },
                            )
                        }
                        if (row.size == 1) Spacer(Modifier.weight(1f))
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
        }
        if (out != null) {
            Row(Modifier.padding(16.dp, 8.dp, 16.dp, 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                FlatButton("Corte", Modifier.weight(0.45f).height(48.dp)) { client.send(cmd("scene_take", "output" to out.id, "cut" to true)) }
                FlatButton(
                    "Mandar ao ar", Modifier.weight(1f).height(48.dp), primary = true, color = C.live,
                    icon = Icons.AutoMirrored.Filled.ArrowRight,
                ) { client.send(cmd("scene_take", "output" to out.id)) }
            }
            Text(
                "Toque na cena = prévia · Toque duplo = direto ao ar · Segure = ajuste rápido",
                color = C.dim, fontSize = 13.sp, textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
            )
        }
    }

    adjust?.let { sc -> out?.let { QuickAdjust(client, s, sc, it) { adjust = null } } }
    bigCam?.let { c ->
        Dialog(onDismissRequest = { bigCam = null }) {
            Column(Modifier.clip(RoundedCornerShape(16.dp)).background(C.s1).padding(12.dp)) {
                CameraThumb(client, c.id, Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(10.dp)))
                Text(c.name, fontWeight = FontWeight.Bold, fontSize = 17.sp, modifier = Modifier.padding(top = 10.dp))
            }
        }
    }
}

@Composable
private fun SceneCard(
    client: LumenClient, s: LiveState, sc: SceneDef, n: Int, program: Boolean, preview: Boolean, modifier: Modifier,
    onTap: () -> Unit, onDouble: () -> Unit, onLong: () -> Unit,
) {
    val color = if (program) C.live else if (preview) C.pr else null
    Row(
        modifier.clip(RoundedCornerShape(16.dp)).background(C.s1)
            .then(if (color != null) Modifier.border(3.dp, color, RoundedCornerShape(16.dp)) else Modifier)
            .pointerInput(sc.id) { detectTapGestures(onTap = { onTap() }, onDoubleTap = { onDouble() }, onLongPress = { onLong() }) }
            .padding(8.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        SceneThumb(client, s, sc, Modifier.weight(1f), radius = 10.dp)
        Column(Modifier.weight(0.9f).height(78.dp)) {
            Text(sc.name, fontWeight = FontWeight.Bold, fontSize = 15.sp, lineHeight = 18.sp, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("$n", color = C.dim, fontSize = 14.sp, modifier = Modifier.weight(1f))
                if (program) Text("NO AR", color = C.live, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                else if (preview) Text("PRÉVIA", color = C.prL, fontSize = 12.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** Desenho simplificado de uma cena: as camadas nas posições certas. */
@Composable
fun SceneThumb(client: LumenClient, s: LiveState, sc: SceneDef?, modifier: Modifier = Modifier, live: Boolean = false, radius: Dp = 14.dp) {
    val general by client.general.collectAsStateWithLifecycle()
    BoxWithConstraints(modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(radius)).background(Color.Black)) {
        val W = maxWidth
        val H = maxHeight
        val k = W.value / 360f // escala dos textos
        if (sc == null || s.mode == "black") return@BoxWithConstraints
        sc.layers.filter { it.visible }.forEach { l ->
            Box(
                Modifier.offset(W * (l.x / 100f), H * (l.y / 100f)).width(W * (l.w / 100f)).height(H * (l.h / 100f))
                    .clip(RoundedCornerShape((l.radius * W.value / 1920f).dp)),
            ) {
                when (l.type) {
                    "background" -> Box(Modifier.fillMaxSize().background(Brush.radialGradient(listOf(Color(0xFF22223A), Color(0xFF0B0C12)))))
                    "photo" -> ScenePhoto(client.host, l)
                    "projection" -> {
                        val text = s.liveSlide?.text?.takeIf { s.mode == "normal" && it.isNotBlank() }
                        Box(
                            Modifier.fillMaxSize().background(Brush.linearGradient(listOf(Color(0xFF1B1D45), Color(0xFF3B1F52)))),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (text != null) Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.padding(4.dp)) {
                                s.liveSlide?.visibleFooter(general.text)?.let { Text(it, color = Color.White, fontWeight = FontWeight.Bold, fontSize = (13 * k * l.w / 100).coerceAtLeast(6f).sp, maxLines = 1) }
                                Text(text, color = Color.White, fontSize = (11 * k * l.w / 100).coerceAtLeast(5f).sp, textAlign = TextAlign.Center, maxLines = 3, lineHeight = (13 * k * l.w / 100).coerceAtLeast(6f).sp)
                            }
                        }
                    }
                    "camera" -> {
                        val id = s.sceneSet.cameraOf(l)?.takeIf { c -> s.cameras.any { it.id == c } }
                        if (id != null && live) CameraThumb(client, id, Modifier.fillMaxSize().graphicsLayer { if (l.mirror) scaleX = -1f })
                        else Box(
                            Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color(0xFF3A2E1C), Color(0xFF14161D)))),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Outlined.Videocam, null, tint = Color.White.copy(alpha = if (id != null) 0.7f else 0.3f), modifier = Modifier.size((22 * k * l.w / 100).coerceAtLeast(10f).dp))
                        }
                    }
                    "caption", "name" -> {
                        val text = if (l.type == "name") s.sceneSet.speaker else s.liveSlide?.text?.takeIf { s.mode == "normal" }.orEmpty()
                        if (text.isNotBlank()) Row(Modifier.fillMaxSize().background(Color(0xCC08090E))) {
                            Box(Modifier.width((3 * k).coerceAtLeast(2f).dp).fillMaxHeight().background(C.pr))
                            Text(
                                text.replace("\n", " "), color = Color.White, fontWeight = FontWeight.Bold, maxLines = if (l.type == "name") 1 else 2,
                                overflow = TextOverflow.Ellipsis, fontSize = (13 * k).coerceAtLeast(6f).sp, lineHeight = (15 * k).coerceAtLeast(7f).sp,
                                modifier = Modifier.align(Alignment.CenterVertically).padding(horizontal = (6 * k).dp),
                            )
                        }
                    }
                    "logo" -> {
                        val full = l.w >= 50
                        Column(
                            Modifier.fillMaxSize().background(if (full) Color.Black else Color.Transparent),
                            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                        ) {
                            Box(Modifier.size(((if (full) 26f else 14f) * k).dp).clip(RoundedCornerShape((6 * k).dp)).background(Brush.linearGradient(listOf(Color(0xFF9B7BFF), Color(0xFF6A45F0)))))
                            if (full) Text(general.churchName.ifBlank { "Igreja" }, color = Color.White, fontSize = (10 * k).coerceAtLeast(6f).sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 4.dp))
                        }
                    }
                }
            }
        }
    }
}

/** Uma imagem da cena, com o corte, a ampliação, o giro e o escurecer feitos no computador. */
@Composable
private fun ScenePhoto(host: Host, l: SceneLayer) {
    val img = netImage(l.file?.let { mediaUrl(host, it) }) ?: return
    Canvas(Modifier.fillMaxSize()) {
        val odd = l.turn % 2 == 1
        // A fonte inteira: o corte esconde as bordas (a caixa já recorta).
        val fw = (1f - (l.crop.left + l.crop.right) / 100f).coerceAtLeast(0.01f)
        val fh = (1f - (l.crop.top + l.crop.bottom) / 100f).coerceAtLeast(0.01f)
        val (bw, bh) = size.width / fw to size.height / fh
        val (iw, ih) = if (odd) img.height to img.width else img.width to img.height
        val (px, py, pw, ph) = photoRect(bw, bh, iw.toFloat(), ih.toFloat(), l)
        val x = px - bw * l.crop.left / 100f
        val y = py - bh * l.crop.top / 100f
        val (w, h) = if (odd) ph to pw else pw to ph
        withTransform({
            translate(x + pw / 2, y + ph / 2)
            scale(if (l.mirror) -1f else 1f, 1f, Offset.Zero)
            rotate(l.turn * 90f, Offset.Zero)
        }) {
            // Escurece a imagem, não o que nela é transparente.
            val v = 1f - l.dark / 100f
            drawImage(
                img, dstOffset = IntOffset((-w / 2).roundToInt(), (-h / 2).roundToInt()), dstSize = IntSize(w.roundToInt(), h.roundToInt()),
                colorFilter = if (l.dark > 0) ColorFilter.tint(Color(v, v, v), BlendMode.Modulate) else null,
            )
        }
    }
}

private val camHttp by lazy { OkHttpClient.Builder().readTimeout(0, TimeUnit.MILLISECONDS).build() }

/** De quanto em quanto tempo a foto de cada câmera é trocada. */
private const val CAMERA_PHOTO_MS = 5_000L

/**
 * Foto de uma câmera (um quadro JPEG do computador), trocada a cada 5 s. Antes era vídeo:
 * 10 quadros por segundo em cada miniatura, pesado para o celular e para o Wi-Fi. Para ver
 * a câmera de verdade, o operador olha o computador; aqui basta saber o que está em cada uma.
 */
@Composable
fun CameraThumb(client: LumenClient, id: String, modifier: Modifier = Modifier) {
    var frame by remember(id) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(id, client.host) {
        while (true) {
            withTimeoutOrNull(4_000) { cameraPhoto(client.host, id) }?.let { frame = it }
            delay(CAMERA_PHOTO_MS)
        }
    }
    Box(modifier.background(Color(0xFF14161D)), contentAlignment = Alignment.Center) {
        val f = frame
        if (f != null) Image(f, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else Icon(Icons.Outlined.Videocam, null, tint = C.dim)
    }
}

/** Um quadro da câmera: conecta, pega o primeiro (o computador manda o mais novo na hora) e fecha. */
private suspend fun cameraPhoto(host: Host, id: String): ImageBitmap? = suspendCancellableCoroutine { cont ->
    val url = "ws://${host.address}:${host.port}/camera/watch?id=" + java.net.URLEncoder.encode(id, "UTF-8")
    val ws = camHttp.newWebSocket(Request.Builder().url(url).build(), object : WebSocketListener() {
        override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
            webSocket.close(1000, null)
            val opts = BitmapFactory.Options().apply { inSampleSize = 2 }
            val bmp = BitmapFactory.decodeByteArray(bytes.toByteArray(), 0, bytes.size, opts)?.asImageBitmap()
            if (cont.isActive) cont.resume(bmp)
        }
        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
            if (cont.isActive) cont.resume(null)
        }
        override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
            if (cont.isActive) cont.resume(null)
        }
    })
    cont.invokeOnCancellation { ws.cancel() }
}

// ---------- Ajuste rápido (prancha 11m) ----------

private data class QuickLayout(val id: String, val label: String)

private val QUICK = listOf(QuickLayout("full", "Cheia"), QuickLayout("side", "Lado a lado"), QuickLayout("6040", "60/40"), QuickLayout("corner", "Canto"))

private fun layerOf(id: String, type: String, x: Float, y: Float, w: Float, h: Float, radius: Int = 0, shadow: String = "none", enter: String = "none") =
    SceneLayer(id = id, type = type, x = x, y = y, w = w, h = h, radius = radius, shadow = shadow, enter = enter)

/** Em que layout rápido a cena está (pela câmera e projeção). */
private fun detect(sc: SceneDef): String {
    val cam = sc.layers.firstOrNull { it.type == "camera" && it.visible }
    val proj = sc.layers.firstOrNull { it.type == "projection" && it.visible }
    return when {
        cam != null && proj != null && proj.w >= 99 -> "corner"
        cam != null && proj != null && cam.w > 55 -> "6040"
        cam != null && proj != null -> "side"
        else -> "full"
    }
}

internal fun rebuild(sc: SceneDef, layout: String, withName: Boolean, withProj: Boolean, withLogo: Boolean, source: String?): SceneDef {
    val first = sc.layers.firstOrNull { it.type == "camera" }
    val camSlot = first?.slot ?: 0
    val cam = { x: Float, y: Float, w: Float, h: Float, r: Int, sh: String -> layerOf("camera", "camera", x, y, w, h, r, sh).copy(slot = camSlot, source = source) }
    val main = buildList {
        when (layout) {
            "full" -> {
                add(cam(0f, 0f, 100f, 100f, 0, "none"))
                if (withProj) add(layerOf("projecao", "projection", 71f, 69f, 26f, 26f, 14, "strong"))
            }
            "side" -> {
                add(layerOf("fundo", "background", 0f, 0f, 100f, 100f))
                add(cam(2f, 26.5f, 47f, 47f, 16, "soft"))
                if (withProj) add(layerOf("projecao", "projection", 51f, 26.5f, 47f, 47f, 16, "soft"))
            }
            "6040" -> {
                add(layerOf("fundo", "background", 0f, 0f, 100f, 100f))
                add(cam(2f, 20f, 60f, 60f, 16, "soft"))
                if (withProj) add(layerOf("projecao", "projection", 64f, 32f, 34f, 34f, 16, "soft"))
            }
            else -> {
                if (withProj) add(layerOf("projecao", "projection", 0f, 0f, 100f, 100f))
                add(cam(71f, 69f, 26f, 26f, 14, "strong"))
            }
        }
    }
    // Camadas que o ajuste rápido não mexe (legenda, outras câmeras) continuam.
    val kept = sc.layers.filter { it.type == "caption" || (it.type == "camera" && (it.slot != camSlot || it.source != first?.source)) }
    val name = sc.layers.firstOrNull { it.type == "name" }
        ?: layerOf("nome", "name", if (layout == "side") 3.5f else 4f, if (layout == "side") 62f else 80f, 34f, 9f, enter = "slide_left")
    val logo = sc.layers.firstOrNull { it.type == "logo" && it.w < 50 } ?: layerOf("logo-canto", "logo", 88f, 4f, 9f, 16f)
    // As imagens continuam, atrás ou na frente do conteúdo como estavam; com uma de fundo, o fundo
    // escuro do layout não entra (igual ao `withPhotos` do computador).
    val content = sc.layers.indexOfFirst { it.type != "photo" && it.type != "background" }.let { if (it < 0) sc.layers.size else it }
    val back = sc.layers.take(content).filter { it.type == "photo" }
    val front = sc.layers.drop(content).filter { it.type == "photo" }
    val covered = back.any { it.visible && it.x <= 0 && it.y <= 0 && it.x + it.w >= 100 && it.y + it.h >= 100 }
    val (dark, rest) = main.partition { it.type == "background" }
    return sc.copy(
        layers = (if (covered) emptyList() else dark) + back + rest + kept + front +
            listOfNotNull(name.takeIf { withName }, logo.takeIf { withLogo }),
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun QuickAdjust(client: LumenClient, s: LiveState, sc: SceneDef, out: OutputConfig, onClose: () -> Unit) {
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var layout by remember { mutableStateOf(detect(sc)) }
    var name by remember { mutableStateOf(sc.layers.any { it.type == "name" && it.visible }) }
    var proj by remember { mutableStateOf(sc.layers.any { it.type == "projection" && it.visible }) }
    var logo by remember { mutableStateOf(sc.layers.any { it.type == "logo" && it.visible && it.w < 50 }) }
    val first = sc.layers.firstOrNull { it.type == "camera" }
    val slot = first?.slot ?: 0
    // Camada com fonte fixa: a escolha muda só esta cena; com vaga, muda a vaga.
    val fixed = first?.source != null
    var camera by remember { mutableStateOf(first?.let { s.sceneSet.cameraOf(it) } ?: s.sceneSet.slots.getOrNull(slot)) }

    ModalBottomSheet(onDismissRequest = onClose, sheetState = sheet, containerColor = C.s1) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(20.dp, 0.dp, 20.dp, 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Ajuste rápido", fontSize = 26.sp, fontWeight = FontWeight.ExtraBold)
            Text("${sc.name} · ${out.name}", color = C.mu, fontSize = 15.sp)
            SectionLabel("Layout", modifier = Modifier.padding(top = 8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                QUICK.forEach { q ->
                    val on = layout == q.id
                    Column(
                        Modifier.weight(1f).clip(RoundedCornerShape(14.dp)).background(C.bg)
                            .then(if (on) Modifier.border(2.dp, C.pr, RoundedCornerShape(14.dp)) else Modifier)
                            .clickable { layout = q.id }.padding(8.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        LayoutIcon(q.id)
                        Text(q.label, fontSize = 13.sp, color = if (on) C.prL else C.tx, modifier = Modifier.padding(top = 6.dp), maxLines = 1)
                    }
                }
            }
            if (s.cameras.isNotEmpty()) {
                SectionLabel(if (fixed) "Câmera desta cena" else "Câmera da vaga ${if (slot == 0) "principal" else "${slot + 1}"}", modifier = Modifier.padding(top = 8.dp))
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    s.cameras.forEach { c ->
                        val on = camera == c.id
                        Column(Modifier.width(140.dp).clickable { camera = c.id }) {
                            CameraThumb(
                                client, c.id,
                                Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(12.dp))
                                    .then(if (on) Modifier.border(3.dp, C.pr, RoundedCornerShape(12.dp)) else Modifier),
                            )
                            Text(c.name, color = if (on) C.prL else C.tx, fontWeight = if (on) FontWeight.Bold else FontWeight.Normal, fontSize = 15.sp, modifier = Modifier.padding(top = 4.dp))
                        }
                    }
                }
            }
            SectionLabel("Camadas", modifier = Modifier.padding(top = 8.dp))
            Toggle2("Nome do pregador", name) { name = it }
            Toggle2("Projeção", proj) { proj = it }
            Toggle2("Logo no canto", logo) { logo = it }
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(C.bg).padding(16.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Icon(Icons.Outlined.DesktopWindows, null, tint = C.mu)
                Text("Mover e redimensionar livremente: no computador", color = C.mu, fontSize = 14.sp)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(top = 4.dp)) {
                FlatButton("Cancelar", Modifier.weight(0.7f).height(46.dp)) { onClose() }
                FlatButton("Aplicar na prévia", Modifier.weight(1f).height(46.dp), primary = true) {
                    if (!fixed && camera != s.sceneSet.slots.getOrNull(slot)) client.send(cmd("set_camera_slot", "slot" to slot, "camera" to camera))
                    val next = rebuild(sc, layout, name, proj, logo, if (fixed) camera else null)
                    client.send(cmd("save_scene", "scene" to LumenJson.encodeToJsonElement(next)))
                    client.send(cmd("scene_preview", "output" to out.id, "scene" to sc.id))
                    onClose()
                }
            }
        }
    }
}

@Composable
private fun LayoutIcon(id: String) {
    val proj = Color(0xFF6B5CC8)
    val cam = Color(0xFFA8814A)
    BoxWithConstraints(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(6.dp)).background(C.s2).padding(4.dp)) {
        val W = maxWidth
        val H = maxHeight
        @Composable
        fun r(c: Color, x: Float, y: Float, w: Float, h: Float) =
            Box(Modifier.offset(W * x, H * y).width(W * w).height(H * h).clip(RoundedCornerShape(2.dp)).background(c))
        when (id) {
            "full" -> r(proj, 0f, 0f, 1f, 1f)
            "side" -> { r(cam, 0f, 0.2f, 0.48f, 0.6f); r(proj, 0.52f, 0.2f, 0.48f, 0.6f) }
            "6040" -> { r(cam, 0f, 0.1f, 0.6f, 0.8f); r(proj, 0.65f, 0.3f, 0.35f, 0.45f) }
            else -> { r(proj, 0f, 0f, 1f, 1f); r(Color(0xFFE0A84E), 0.68f, 0.62f, 0.28f, 0.3f) }
        }
    }
}

@Composable
private fun Toggle2(label: String, on: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().clickable { onChange(!on) }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(label, fontSize = 18.sp, modifier = Modifier.weight(1f))
        Switch(
            checked = on, onCheckedChange = onChange,
            colors = SwitchDefaults.colors(checkedTrackColor = C.pr, checkedThumbColor = Color.White, uncheckedTrackColor = C.s2, uncheckedThumbColor = Color.White, uncheckedBorderColor = C.s2),
        )
    }
}
