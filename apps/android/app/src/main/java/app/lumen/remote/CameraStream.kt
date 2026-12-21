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
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString.Companion.toByteString
import java.io.ByteArrayOutputStream

/**
 * Transmite a câmera para o Lumen: cada quadro vira um JPEG e vai pelo
 * WebSocket `/camera/publish`. Se a rede estiver lenta, pula quadros em vez de
 * acumular atraso (o telão mostra sempre o mais novo).
 */
class CameraStream(private val client: LumenClient, private val id: String, private val name: String) : ImageAnalysis.Analyzer {
    enum class Status { Connecting, Live, Offline, Denied }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _status = MutableStateFlow(Status.Connecting)
    val status: StateFlow<Status> = _status.asStateFlow()
    private val _fps = MutableStateFlow(0)
    /** Quadros por segundo que estão saindo de verdade. */
    val fps: StateFlow<Int> = _fps.asStateFlow()

    @Volatile private var ws: WebSocket? = null
    @Volatile private var closed = false
    @Volatile var maxFps = 15
    @Volatile var quality = 70
    private var last = 0L
    private var sent = 0
    private var windowStart = 0L
    private val out = ByteArrayOutputStream(256 * 1024)

    fun start() {
        closed = false
        open()
    }

    private fun open() {
        _status.value = Status.Connecting
        val req = Request.Builder().url(client.cameraUrl(id, name)).build()
        ws = client.httpClient.newWebSocket(req, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                _status.value = Status.Live
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) =
                dropped(response?.code == 401)

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) = dropped(false)
        })
    }

    private fun dropped(denied: Boolean) {
        ws = null
        if (closed) return
        _status.value = if (denied) Status.Denied else Status.Offline
        scope.launch {
            delay(if (denied) 5000 else 1500)
            if (!closed) open()
        }
    }

    fun stop() {
        closed = true
        ws?.close(1000, null)
        ws = null
        scope.cancel()
    }

    override fun analyze(image: ImageProxy) {
        image.use { img ->
            val socket = ws ?: return
            val now = System.currentTimeMillis()
            if (now - last < 1000L / maxFps) return
            // Rede não deu conta do quadro anterior: pula este.
            if (socket.queueSize() > 400_000) return
            last = now
            var bmp = img.toBitmap()
            val rot = img.imageInfo.rotationDegrees
            if (rot != 0) {
                val m = Matrix().apply { postRotate(rot.toFloat()) }
                val r = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true)
                bmp.recycle()
                bmp = r
            }
            out.reset()
            bmp.compress(Bitmap.CompressFormat.JPEG, quality, out)
            bmp.recycle()
            socket.send(out.toByteArray().toByteString())
            sent++
            if (now - windowStart >= 1000) {
                _fps.value = sent
                sent = 0
                windowStart = now
            }
        }
    }
}
