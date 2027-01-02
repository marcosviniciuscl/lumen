package app.lumen.remote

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
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.json.booleanOrNull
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
class CameraStream(private val client: LumenClient, private val id: String, private val name: String) : ImageAnalysis.Analyzer {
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
    private val auto = AutoRate()
    private var skipped = 0
    private var weakSeconds = 0
    private val _weak = MutableStateFlow(Weak.No)
    /** A rede não está dando conta (para a tela sugerir o que fazer). */
    val weak: StateFlow<Weak> = _weak.asStateFlow()
    private val bitrate get() = if (quality == Quality.Auto) auto.bitrate else quality.bitrate
    private val rate get() = if (quality == Quality.Auto) auto.fps else quality.fps
    /** O computador abre H.264 (ele diz ao conectar). */
    @Volatile private var h264 = false
    /** O chip deste celular não conseguiu: fica no JPEG. */
    private var noChip = false
    /** Conexão nova: começa de novo com um quadro inteiro. */
    @Volatile private var restart = false
    private var encoder: CameraEncoder? = null
    private val lock = Any()
    private var due = 0L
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
        ws = client.httpClient.newWebSocket(req, object : WebSocketListener() {
            override fun onMessage(webSocket: WebSocket, text: String) {
                val m = runCatching { LumenJson.parseToJsonElement(text).jsonObject }.getOrNull() ?: return
                m["h264"]?.jsonPrimitive?.booleanOrNull?.let { h264 = it }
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

    /** [from] antigo (trocado pelo cabo) não conta. */
    private fun dropped(from: WebSocket, denied: Boolean) {
        if (from !== ws) return
        ws = null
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
        scope.cancel()
        synchronized(lock) { closeEncoder() }
    }

    override fun analyze(image: ImageProxy) {
        image.use { img ->
            val socket = ws ?: return
            val now = System.currentTimeMillis()
            synchronized(lock) {
                if (closed) return
                val chip = h264 && !noChip
                val step = 1000L / (if (chip) rate else quality.jpegFps)
                // Folga de 5 ms: a câmera não entrega os quadros em intervalos exatos.
                if (now < due - 5) return
                // Rede não deu conta dos quadros anteriores: pula este, antes de comprimir.
                val limit = if (chip) bitrate / 8 / 4 else 400_000
                due = maxOf(due + step, now)
                if (socket.queueSize() > limit) {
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
        val done = sent.getAndSet(0)
        val lost = synchronized(lock) { skipped.also { skipped = 0 } }
        _fps.value = done
        windowStart = now
        val bad = if (quality == Quality.Auto) auto.second(done, lost) else lost > 0 && lost * 5 >= done + lost
        // Dois segundos ruins para avisar, e o aviso fica um pouco depois de melhorar.
        weakSeconds = if (bad) minOf(weakSeconds + 1, 6) else maxOf(weakSeconds - 1, 0)
        val worst = quality == Quality.Low || (quality == Quality.Auto && auto.atBottom)
        _weak.value = if (weakSeconds < 2) Weak.No else if (worst) Weak.Worst else Weak.Yes
    }

    private fun video(socket: WebSocket, img: ImageProxy) {
        val w = img.width and 1.inv()
        val h = img.height and 1.inv()
        val turn = img.imageInfo.rotationDegrees
        try {
            val now = encoder
            if (now == null || restart || now.width != w || now.height != h || now.rotation != turn || now.bitrate != bitrate) {
                restart = false
                closeEncoder()
                socket.send("""{"width":$w,"height":$h,"rotation":$turn}""")
                encoder = CameraEncoder(w, h, turn, bitrate, rate) { frame ->
                    if (socket.send(frame.toByteString())) sent.incrementAndGet()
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
        if (socket.send(out.toByteArray().toByteString())) sent.incrementAndGet()
    }
}
