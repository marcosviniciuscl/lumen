package app.lumen.remote

import android.content.Context
import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.view.Surface
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import java.net.InetAddress
import java.nio.ByteBuffer

/** Um quadro do telão em H.264: número, tamanho da imagem, se é inteiro e os dados. */
internal class ScreenFrame(val seq: Int, val width: Int, val height: Int, val key: Boolean, private val from: ByteArray, private val at: Int) {
    val size get() = from.size - at
    fun into(buffer: ByteBuffer) { buffer.put(from, at, size) }

    companion object {
        private const val HEAD = 9

        /** O pacote que o Lumen manda (`ScreenFrame::packet`, em `screen.rs`). */
        fun read(packet: ByteArray): ScreenFrame? {
            if (packet.size <= HEAD) return null
            val b = ByteBuffer.wrap(packet)
            return ScreenFrame(b.int, b.short.toInt() and 0xFFFF, b.short.toInt() and 0xFFFF, b.get().toInt() != 0, packet, HEAD)
        }
    }
}

/** Separa os quadros que o SRT entrega emendados. Perdeu um pedaço: procura a marca do próximo. */
internal class ScreenSplitter {
    private var held = ByteArray(0)

    fun add(bytes: ByteArray, count: Int): List<ByteArray> {
        held = held.copyOf(held.size + count).also { System.arraycopy(bytes, 0, it, it.size - count, count) }
        val out = mutableListOf<ByteArray>()
        var at = 0
        while (true) {
            at = mark(at)
            if (held.size - at < 8) break
            val n = ByteBuffer.wrap(held, at + 4, 4).int
            if (n !in 1..MAX) { at++; continue }
            if (held.size - at - 8 < n) {
                // O começo do quadro seguinte no meio deste: este veio faltando.
                val next = mark(at + 4)
                if (held.size - next < 4) break
                at = next
                continue
            }
            out += held.copyOfRange(at + 8, at + 8 + n)
            at += 8 + n
        }
        held = held.copyOfRange(at, held.size)
        return out
    }

    /** Onde está a próxima marca; sem nenhuma, os últimos 3 bytes, que podem ser o começo de uma. */
    private fun mark(from: Int): Int {
        for (i in from..held.size - 4) if (MARK.indices.all { held[i + it] == MARK[it] }) return i
        return maxOf(from, held.size - 3)
    }

    private companion object {
        val MARK = "LMN1".toByteArray()
        const val MAX = 4_000_000
    }
}

/**
 * O telão em vídeo, desenhado pelo computador (`/screen/video`): cabo USB se houver; no Wi-Fi, por SRT
 * ou WebRTC (a escolha do Lumen) ou pelo próprio WebSocket, se a rede não deixar. Reconecta sozinho.
 */
class ScreenStream(private val context: Context, private val client: LumenClient, private val id: String) {
    /** [Page]: o computador não manda vídeo (Lumen antigo, celulares demais): abre a página, como as TVs. */
    enum class Status { Connecting, Live, Page }

    /** [path]: `cable`, `srt`, `webrtc` ou `direct`. */
    data class Info(val status: Status = Status.Connecting, val path: String = "", val height: Int = 0)

    private val _info = MutableStateFlow(Info())
    val info: StateFlow<Info> = _info.asStateFlow()

    private val lock = Any()
    private var scope: CoroutineScope? = null
    private var ws: WebSocket? = null
    private var cable = false
    private var surface: Surface? = null
    private var decoder: ScreenDecoder? = null
    private var srt: SrtScreen? = null
    private var rtc: RtcScreen? = null
    /** Onde o WebRTC desenha (ele traz o próprio player). */
    private var renderer: org.webrtc.VideoSink? = null
    /** O SRT ou o WebRTC não passou nesta rede. */
    private var noUdp = false
    private var last = 0
    /** Perdeu um quadro: só continua a partir de um inteiro. */
    private var broken = true
    private var asked = 0L
    /** Ligações seguidas que acabaram sem nenhum quadro. */
    private var empty = 0
    private var framed = false
    private var linkTimer: Job? = null
    private var keyTimer: Job? = null

    fun start() = synchronized(lock) {
        if (scope != null) return
        val s = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        scope = s
        open()
        // No Wi-Fi, olha se o cabo apareceu, e passa para ele.
        s.launch {
            while (true) {
                delay(3000)
                if (!synchronized(lock) { cable || ws == null } && client.cableThere()) synchronized(lock) {
                    val wifi = ws
                    ws = null
                    dropLinks()
                    wifi?.close(1000, null)
                    connect(true)
                }
            }
        }
        Unit
    }

    fun stop() = synchronized(lock) {
        scope?.cancel()
        scope = null
        val old = ws
        ws = null
        dropLinks()
        old?.close(1000, null)
        decoder?.close()
        decoder = null
        if (_info.value.status != Status.Page) _info.value = Info()
    }

    /** Onde desenhar; `null`: a tela do celular sumiu. */
    fun surface(s: Surface?) = synchronized(lock) {
        if (surface === s) return
        surface = s
        decoder?.close()
        decoder = null
        if (s != null) askKey()
    }

    fun renderer(r: org.webrtc.VideoSink?) = synchronized(lock) {
        renderer = r
        rtc?.show(r)
    }

    private fun open() {
        scope?.launch {
            val usb = client.cableThere()
            synchronized(lock) { if (scope != null && ws == null) connect(usb) }
        }
    }

    private fun connect(usb: Boolean) {
        cable = usb
        framed = false
        broken = true
        val req = Request.Builder().url(client.screenUrl(id, usb)).build()
        ws = client.httpClient.newWebSocket(req, object : WebSocketListener() {
            override fun onMessage(webSocket: WebSocket, text: String) = synchronized(lock) { if (webSocket === ws) told(text) }
            override fun onMessage(webSocket: WebSocket, bytes: ByteString) =
                synchronized(lock) { if (webSocket === ws) ScreenFrame.read(bytes.toByteArray())?.let(::frame) ?: Unit }
            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) = dropped(webSocket, response?.code)
            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) { webSocket.close(1000, null) }
            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) = dropped(webSocket, null)
        })
    }

    private fun dropped(from: WebSocket, code: Int?) = synchronized(lock) {
        if (from !== ws) return
        ws = null
        dropLinks()
        empty = if (framed || code != null) 0 else empty + 1
        // Lumen antigo, tela recusada, ou o computador responde mas nunca manda imagem (sem placa de vídeo).
        if (code == 404 || code == 403 || code == 409 || (empty >= 3 && client.status.value == LumenClient.Status.Online)) {
            _info.value = Info(Status.Page)
            return
        }
        _info.value = _info.value.copy(status = Status.Connecting)
        scope?.launch {
            delay(if (code == 401) 5000 else if (cable) 200 else 1500)
            open()
        }
        Unit
    }

    /** O computador disse por onde vai mandar. */
    private fun told(text: String) {
        val m = runCatching { LumenJson.parseToJsonElement(text).jsonObject }.getOrNull() ?: return
        if ("answer" in m) {
            val sdp = m["answer"]?.jsonPrimitive?.contentOrNull
            if (sdp == null) direct() else rtc?.answer(sdp)
            return
        }
        val path = m["path"]?.jsonPrimitive?.contentOrNull ?: return
        dropLinks()
        broken = true
        _info.value = Info(Status.Connecting, if (cable) "cable" else path)
        when {
            path == "direct" -> {}
            noUdp -> direct()
            path == "srt" -> {
                val port = m["port"]?.jsonPrimitive?.intOrNull ?: return direct()
                val key = m["key"]?.jsonPrimitive?.contentOrNull ?: return direct()
                srt = SrtScreen(client.computer.address, port, key, onUp = { from -> synchronized(lock) { if (from === srt) up() } },
                    onFrame = { from, p -> synchronized(lock) { if (from === srt) ScreenFrame.read(p)?.let(::frame) } },
                    onDown = { from -> synchronized(lock) { if (from === srt) lost(from.wasUp) } })
                waitLink { srt?.wasUp == true }
            }
            path == "webrtc" -> {
                rtc = runCatching { webrtc() }.getOrNull() ?: return direct()
                waitLink { rtc?.wasUp == true }
            }
            else -> direct()
        }
    }

    private fun webrtc(): RtcScreen {
        val host = runCatching { InetAddress.getByName(client.computer.address).hostAddress }.getOrNull() ?: client.computer.address
        return RtcScreen(context, onOffer = { from, sdp ->
            val offer = buildJsonObject { putJsonObject("webrtc") { put("offer", sdp); put("host", host) } }
            later(from) { ws?.send(offer.toString()) }
        }, onUp = { from -> later(from) { live(0) } }, onSize = { from, h -> later(from) { live(h) } },
            onDown = { from -> later(from) { lost(from.wasUp) } }).also { it.show(renderer) }
    }

    /** Os avisos do WebRTC chegam nas linhas dele, que não podem esperar por esta. */
    private fun later(from: RtcScreen, run: () -> Unit) {
        scope?.launch { synchronized(lock) { if (from === rtc) run() } }
    }

    private fun live(height: Int) {
        framed = true
        val old = _info.value
        _info.value = Info(Status.Live, "webrtc", if (height > 0) height else old.height)
    }

    /** O SRT ligou: pede o primeiro quadro. */
    private fun up() {
        asked = 0
        askKey()
    }

    /** Nunca ligou: esta rede não deixa. Ligou e caiu: começa de novo. */
    private fun lost(wasUp: Boolean) {
        if (!wasUp) direct() else ws?.cancel()
    }

    private fun waitLink(isUp: () -> Boolean) {
        linkTimer = scope?.launch {
            delay(8000)
            synchronized(lock) { if (!isUp()) direct() }
        }
    }

    private fun direct() {
        noUdp = true
        dropLinks()
        ws?.send("""{"direct":true}""")
    }

    private fun dropLinks() {
        linkTimer?.cancel()
        linkTimer = null
        srt?.close()
        srt = null
        rtc?.close()
        rtc = null
    }

    private fun askKey() {
        val wait = asked + 1000 - System.currentTimeMillis()
        if (wait > 0) {
            // Com a tela parada não vem outro quadro para pedir de novo: o pedido fica marcado.
            if (keyTimer?.isActive != true) keyTimer = scope?.launch {
                delay(wait)
                synchronized(lock) { if (broken || decoder == null) askKey() }
            }
            return
        }
        asked = System.currentTimeMillis()
        ws?.send("""{"key":true}""")
    }

    private fun frame(f: ScreenFrame) {
        framed = true
        val gap = f.seq != last + 1
        last = f.seq
        if (f.key) broken = false else if (gap) broken = true
        val to = surface
        if (broken || to == null) {
            seen(f.seq)
            if (broken) askKey()
            return
        }
        var d = decoder
        if (f.key && (d == null || d.failed || d.width != f.width || d.height != f.height)) {
            d?.close()
            d = runCatching { ScreenDecoder(f.width, f.height, to, ::seen) }.getOrNull()
            decoder = d
        }
        if (d == null || d.failed || !d.add(f)) {
            // O player parou, ou não dá conta: recomeça de um quadro inteiro.
            d?.close()
            decoder = null
            broken = true
            askKey()
            return
        }
        val now = Info(Status.Live, _info.value.path, f.height)
        if (_info.value != now) _info.value = now
    }

    private fun seen(seq: Int) {
        ws?.send("""{"seen":${seq.toUInt()}}""")
    }
}

/** O player: o chip do celular abre o H.264 e desenha na hora, sem guardar quadros. */
private class ScreenDecoder(val width: Int, val height: Int, surface: Surface, private val onIn: (Int) -> Unit) {
    private val thread = HandlerThread("lumen-tela").apply { start() }
    private val codec = MediaCodec.createDecoderByType("video/avc")
    private val frames = ArrayDeque<ScreenFrame>()
    private val inputs = ArrayDeque<Int>()
    private var closed = false
    @Volatile var failed = false
        private set

    init {
        try {
            codec.setCallback(object : MediaCodec.Callback() {
                override fun onInputBufferAvailable(c: MediaCodec, index: Int) {
                    synchronized(frames) { inputs.addLast(index) }
                    feed()
                }

                override fun onOutputBufferAvailable(c: MediaCodec, index: Int, info: MediaCodec.BufferInfo) {
                    runCatching { c.releaseOutputBuffer(index, true) }
                }

                override fun onError(c: MediaCodec, e: MediaCodec.CodecException) { failed = true }
                override fun onOutputFormatChanged(c: MediaCodec, format: MediaFormat) {}
            }, Handler(thread.looper))
            val format = MediaFormat.createVideoFormat("video/avc", width, height).apply {
                setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, width * height)
                setInteger(MediaFormat.KEY_PRIORITY, 0)
                if (Build.VERSION.SDK_INT >= 30) setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
            }
            codec.configure(format, surface, null, 0)
            codec.start()
        } catch (e: Exception) {
            close()
            throw e
        }
    }

    /** `false`: o player está atrasado demais. */
    fun add(f: ScreenFrame): Boolean {
        synchronized(frames) {
            if (closed || frames.size > 12) return false
            frames.addLast(f)
        }
        feed()
        return true
    }

    private fun feed() {
        while (true) {
            val f = synchronized(frames) {
                if (closed || frames.isEmpty() || inputs.isEmpty()) return
                val f = frames.removeFirst()
                val index = inputs.removeFirst()
                try {
                    f.into(codec.getInputBuffer(index)!!)
                    codec.queueInputBuffer(index, 0, f.size, System.nanoTime() / 1000, if (f.key) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0)
                } catch (_: Exception) {
                    failed = true
                    return
                }
                f
            }
            onIn(f.seq)
        }
    }

    fun close() {
        synchronized(frames) {
            if (closed) return
            closed = true
            frames.clear()
        }
        runCatching { codec.stop() }
        runCatching { codec.release() }
        thread.quitSafely()
    }
}
