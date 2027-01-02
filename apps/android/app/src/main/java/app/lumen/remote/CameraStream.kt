package app.lumen.remote

import kotlinx.serialization.json.putJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.buildJsonObject
import java.net.InetAddress
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Matrix
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString.Companion.toByteString
import java.io.ByteArrayOutputStream
import java.util.concurrent.atomic.AtomicInteger

/**
 * Transmite a câmera para o Lumen pelo WebSocket `/camera/publish`. Em H.264, comprimido pelo chip
 * ([CameraEncoder]), quando o computador diz que abre; senão (Lumen antigo, celular que não consegue),
 * cada quadro vira um JPEG. Se a rede estiver lenta, pula quadros em vez de acumular atraso (o telão
 * mostra sempre o mais novo).
 */
/** Marca de "quadro novo" do H.264, a mesma que o Lumen põe nos quadros do WebSocket. */
private val NEXT_FRAME = byteArrayOf(0, 0, 0, 1, 9, 0xF0.toByte())

class CameraStream(
    private val context: Context,
    private val client: LumenClient,
    private val id: String,
    private val name: String,
) : ImageAnalysis.Analyzer {
    enum class Status { Connecting, Live, Offline, Denied }
    /** [Worst]: nem baixando mais a qualidade resolve. */
    enum class Weak { No, Yes, Worst }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _status = MutableStateFlow(Status.Connecting)
    val status: StateFlow<Status> = _status.asStateFlow()
    private val _fps = MutableStateFlow(0)
    /** Quadros por segundo que estão saindo de verdade. */
    val fps: StateFlow<Int> = _fps.asStateFlow()

    private val _cable = MutableStateFlow(false)
    /** A imagem está indo pelo cabo USB. */
    val cable: StateFlow<Boolean> = _cable.asStateFlow()

    @Volatile private var ws: WebSocket? = null
    @Volatile private var closed = false
    @Volatile var quality = Quality.Auto
    /** Limite de quadros por segundo pedido pelo computador (0 = o da qualidade). */
    @Volatile var fpsLimit = 0
    /** O computador mandou parar de filmar por enquanto. */
    @Volatile var paused = false
    /** Quanto a imagem precisa girar para ficar em pé. */
    @Volatile var rotation = 0
        private set
    private val _orders = MutableSharedFlow<JsonObject>(extraBufferCapacity = 64)
    /** O que o computador pede: zoom, outra lente, flash… */
    val orders: SharedFlow<JsonObject> = _orders.asSharedFlow()
    /** Quando a câmera entregou o último quadro. */
    @Volatile var lastFrame = 0L
        private set
    private val bytes = AtomicLong()
    @Volatile var kbps = 0
        private set
    private val auto = AutoRate()
    private var skipped = 0
    private var weakSeconds = 0
    private val _weak = MutableStateFlow(Weak.No)
    /** A rede não está dando conta (para a tela sugerir o que fazer). */
    val weak: StateFlow<Weak> = _weak.asStateFlow()
    private val bitrate get() = if (quality == Quality.Auto) auto.bitrate else quality.bitrate
    private val rate get() = capped(if (quality == Quality.Auto) auto.fps else quality.fps)
    private fun capped(fps: Int) = if (fpsLimit > 0) minOf(fps, fpsLimit) else fps
    /** O computador abre H.264 (ele diz ao conectar). */
    @Volatile private var h264 = false
    /** O chip deste celular não conseguiu: fica no JPEG. */
    private var noChip = false
    /** O computador recebe por SRT. */
    @Volatile private var srtThere = false
    /** A ligação SRT, quando o computador já disse a porta. */
    @Volatile private var srt: SrtLink? = null
    /** O formato já foi avisado e a porta do SRT ainda não chegou. */
    @Volatile private var asked = false
    /** O SRT não passou nesta rede (UDP bloqueado): segue pelo WebSocket. */
    @Volatile private var noSrt = false
    /** O computador recebe por WebRTC (a outra escolha nas configurações dele). */
    @Volatile private var rtcThere = false
    @Volatile private var rtc: RtcLink? = null
    private var rtcShape = ""
    /** O WebRTC não passou nesta rede: segue pelo WebSocket. */
    @Volatile private var noRtc = false
    /** Conexão nova: começa de novo com um quadro inteiro. */
    @Volatile private var restart = false
    private var encoder: CameraEncoder? = null
    private val lock = Any()
    private var due = 0L
    /** O tamanho pedido para a ligação SRT. */
    private var shape = ""
    /** A ligação SRT de agora chegou a subir. */
    @Volatile private var everUp = false
    private val sent = AtomicInteger()
    private var windowStart = 0L
    private val out = ByteArrayOutputStream(256 * 1024)

    fun start() {
        closed = false
        open()
        // No Wi-Fi, olha se o cabo apareceu, e passa para ele.
        scope.launch {
            while (true) {
                delay(3000)
                val wifi = ws
                if (!_cable.value && wifi != null && _status.value == Status.Live && client.cableThere() && !closed) {
                    ws = null
                    wifi.close(1000, null)
                    connect(true)
                }
            }
        }
    }

    private fun open() {
        _status.value = Status.Connecting
        scope.launch {
            val usb = client.cableThere()
            if (!closed) connect(usb)
        }
    }

    private fun connect(usb: Boolean) {
        _cable.value = usb
        val req = Request.Builder().url(client.cameraUrl(id, name, usb)).build()
        h264 = false
        srtThere = false
        rtcThere = false
        dropSrt()
        dropRtc()
        ws = client.httpClient.newWebSocket(req, object : WebSocketListener() {
            override fun onMessage(webSocket: WebSocket, text: String) {
                val m = runCatching { LumenJson.parseToJsonElement(text).jsonObject }.getOrNull() ?: return
                m["srt"]?.jsonPrimitive?.booleanOrNull?.let { srtThere = it }
                m["webrtc"]?.jsonPrimitive?.booleanOrNull?.let { rtcThere = it }
                (m["control"] as? JsonObject)?.let { if (webSocket === ws) _orders.tryEmit(it) }
                if ("h264" in m) {
                    // O computador trocou a escolha: começa de novo pelo caminho dele.
                    noSrt = false
                    noRtc = false
                    dropSrt()
                    dropRtc()
                    restart = true
                }
                if ("answer" in m) {
                    val sdp = m["answer"]?.jsonPrimitive?.contentOrNull
                    if (sdp == null) noRtc = true
                    if (webSocket === ws) if (sdp == null) dropRtc() else rtc?.answer(sdp)
                }
                m["h264"]?.jsonPrimitive?.booleanOrNull?.let { h264 = it }
                if ("link" in m) offer(webSocket, m["link"] as? JsonObject)
            }

            override fun onOpen(webSocket: WebSocket, response: Response) {
                if (webSocket !== ws) return
                restart = true
                _status.value = Status.Live
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) =
                dropped(webSocket, response?.code == 401)

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) = dropped(webSocket, false)
        })
    }

    /** A porta e a senha do SRT que o computador abriu; `null`: ele não conseguiu. */
    private fun offer(from: WebSocket, link: JsonObject?) {
        if (from !== ws || closed) return
        val port = link?.get("port")?.jsonPrimitive?.intOrNull
        val key = link?.get("key")?.jsonPrimitive?.contentOrNull
        srt?.close()
        srt = null
        if (port == null || key == null) noSrt = true
        else srt = SrtLink(client.computer.address, port, key) { failed ->
            if (failed === srt) {
                // Nunca conectou: a rede não deixa. Conectou e caiu: pede outra porta.
                if (!everUp) noSrt = true
                dropSrt()
                restart = true
            }
        }
        everUp = false
        asked = false
    }

    /** Conta ao computador como o celular está. */
    fun report(status: JsonObject) {
        ws?.send(buildJsonObject { put("status", status) }.toString())
    }

    /** Por onde a imagem está indo. */
    val path get() = when {
        _cable.value -> "cable"
        rtc != null -> "webrtc"
        srt != null -> "srt"
        else -> "direct"
    }

    private fun dropRtc() {
        rtc?.close()
        rtc = null
    }

    /** Por WebRTC quem cuida de ritmo, taxa e compressão é ele: só entrega os quadros. */
    private fun rtcFrame(socket: WebSocket, img: ImageProxy) {
        val turn = img.imageInfo.rotationDegrees
        val (w, h) = if (turn % 180 == 90) (img.height and 1.inv()) to (img.width and 1.inv()) else (img.width and 1.inv()) to (img.height and 1.inv())
        val shape = "${w}x$h"
        // Em Auto o WebRTC escolhe, até o teto da Alta.
        val max = if (quality == Quality.Auto) 6_000_000 else quality.bitrate
        var link = rtc
        if (link != null && link.givenUp) {
            noRtc = true
            dropRtc()
            restart = true
            return
        }
        if (link == null || rtcShape != shape) {
            closeEncoder()
            dropRtc()
            rtcShape = shape
            val host = runCatching { InetAddress.getByName(client.computer.address).hostAddress }.getOrNull() ?: client.computer.address
            link = runCatching {
                RtcLink(context, max, capped(quality.fps), onOffer = { sdp ->
                    val offer = buildJsonObject {
                        putJsonObject("webrtc") {
                            put("offer", sdp)
                            put("host", host)
                            put("width", w)
                            put("height", h)
                        }
                    }
                    socket.send(offer.toString())
                }, onDown = { failed ->
                    if (failed === rtc) {
                        // Caiu depois de ligado: tenta de novo. Nunca ligou: a rede não deixa.
                        if (!failed.wasConnected) noRtc = true
                        scope.launch { if (failed === rtc) dropRtc() }
                        restart = true
                    }
                })
            }.getOrNull()
            if (link == null) {
                noRtc = true
                return
            }
            rtc = link
        }
        link.limit(max, capped(quality.fps))
        link.send(img)
    }

    private fun dropSrt() {
        srt?.close()
        srt = null
        asked = false
    }

    /** [from] antigo (trocado pelo cabo) não conta. */
    private fun dropped(from: WebSocket, denied: Boolean) {
        if (from !== ws) return
        ws = null
        dropSrt()
        dropRtc()
        if (closed) return
        _status.value = if (denied) Status.Denied else Status.Offline
        scope.launch {
            delay(if (denied) 5000 else if (_cable.value) 200 else 1500)
            if (!closed) open()
        }
    }

    fun stop() {
        closed = true
        ws?.close(1000, null)
        ws = null
        dropSrt()
        dropRtc()
        scope.cancel()
        synchronized(lock) { closeEncoder() }
    }

    override fun analyze(image: ImageProxy) {
        image.use { img ->
            val now = System.currentTimeMillis()
            lastFrame = now
            val socket = ws ?: return
            synchronized(lock) {
                if (closed) return
                rotation = img.imageInfo.rotationDegrees
                if (paused) {
                    // Volta com um quadro inteiro.
                    restart = true
                    return@synchronized
                }
                val chip = h264 && !noChip
                if (rtcThere && !noRtc && !_cable.value) {
                    rtcFrame(socket, img)
                    return@synchronized
                }
                if (rtc != null) {
                    // Passou ao cabo, ou o WebRTC não deu: recomeça pelo outro caminho.
                    dropRtc()
                    restart = true
                }
                val step = 1000L / (if (chip) rate else capped(quality.jpegFps))
                // Folga de 5 ms: a câmera não entrega os quadros em intervalos exatos.
                if (now < due - 5) return
                // Rede não deu conta dos quadros anteriores: pula este, antes de comprimir.
                val limit = if (chip) bitrate / 8 / 4 else 400_000
                due = maxOf(due + step, now)
                val link = srt
                link?.let { if (it.ready) everUp = true }
                if (socket.queueSize() + (link?.queued() ?: 0) > limit) {
                    skipped++
                    return@synchronized
                }
                if (chip) video(socket, img) else {
                    closeEncoder()
                    photo(socket, img)
                }
            }
            if (now - windowStart >= 1000) second(now)
        }
    }

    /** Uma vez por segundo: os quadros por segundo e o quanto a rede aguentou. */
    private fun second(now: Long) {
        val link = rtc
        link?.measure()
        val done = link?.fps ?: sent.getAndSet(0)
        val out = bytes.getAndSet(0)
        kbps = link?.kbps ?: (out * 8 / maxOf(now - windowStart, 1)).toInt()
        val lost = synchronized(lock) { skipped.also { skipped = 0 } }
        _fps.value = done
        windowStart = now
        val bad = when {
            link != null -> link.limited
            quality == Quality.Auto -> auto.second(done, lost)
            else -> lost > 0 && lost * 5 >= done + lost
        }
        // Dois segundos ruins para avisar, e o aviso fica um pouco depois de melhorar.
        weakSeconds = if (bad) minOf(weakSeconds + 1, 6) else maxOf(weakSeconds - 1, 0)
        val worst = quality == Quality.Low || (quality == Quality.Auto && auto.atBottom)
        _weak.value = if (weakSeconds < 2) Weak.No else if (worst) Weak.Worst else Weak.Yes
    }

    private fun video(socket: WebSocket, img: ImageProxy) {
        val w = img.width and 1.inv()
        val h = img.height and 1.inv()
        val turn = img.imageInfo.rotationDegrees
        val useSrt = srtThere && !noSrt && !_cable.value
        // Esperando a porta do SRT, ou a ligação subir: sem compressor por enquanto.
        if (useSrt && (asked || srt?.ready == false)) return
        try {
            val now = encoder
            if (now == null || restart || (useSrt && srt == null) || now.width != w || now.height != h || now.rotation != turn || now.bitrate != bitrate) {
                restart = false
                closeEncoder()
                val format = """{"width":$w,"height":$h,"rotation":$turn"""
                if (!useSrt) socket.send("$format}")
                else if (srt == null || shape != format) {
                    // O computador abre a porta e responde; o compressor começa quando ela ligar.
                    // Mudar só a taxa não pede outra porta.
                    dropSrt()
                    shape = format
                    asked = true
                    restart = true
                    socket.send("$format,\"srt\":true}")
                    return
                }
                encoder = CameraEncoder(w, h, turn, bitrate, rate) { frame ->
                    val link = srt
                    // A marca de "quadro novo" faz o computador soltar o quadro na hora.
                    if (link != null) link.send(frame + NEXT_FRAME) { sent.incrementAndGet(); bytes.addAndGet(frame.size.toLong()) }
                    else if (socket.send(frame.toByteString())) { sent.incrementAndGet(); bytes.addAndGet(frame.size.toLong()) }
                }
            }
            encoder?.encode(img)
            if (encoder?.failed == true) error("sem imagem")
        } catch (_: Exception) {
            noChip = true
            closeEncoder()
        }
    }

    private fun closeEncoder() {
        encoder?.close()
        encoder = null
    }

    private fun photo(socket: WebSocket, img: ImageProxy) {
        var bmp = img.toBitmap()
        val rot = img.imageInfo.rotationDegrees
        if (rot != 0) {
            val m = Matrix().apply { postRotate(rot.toFloat()) }
            val r = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true)
            bmp.recycle()
            bmp = r
        }
        out.reset()
        bmp.compress(Bitmap.CompressFormat.JPEG, quality.jpeg, out)
        bmp.recycle()
        val photo = out.toByteArray()
        if (socket.send(photo.toByteString())) {
            sent.incrementAndGet()
            bytes.addAndGet(photo.size.toLong())
        }
    }
}
