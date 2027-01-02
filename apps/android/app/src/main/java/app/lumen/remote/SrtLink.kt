package app.lumen.remote

import io.github.thibaultbee.srtdroid.core.enums.SockOpt
import io.github.thibaultbee.srtdroid.core.enums.Transtype
import io.github.thibaultbee.srtdroid.core.models.SrtSocket
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/**
 * Manda o H.264 ao computador por SRT: UDP, cifrado com a senha que o Lumen deu pelo WebSocket, e o
 * que se perde é pedido de novo dentro de [LATENCY_MS]. Um engasgo não atrasa o que vem depois.
 */
internal class SrtLink(
    private val host: String,
    private val port: Int,
    private val key: String,
    /** Não conectou, ou caiu. */
    private val onDown: (SrtLink) -> Unit,
) {
    /** Uma linha só: conectar e enviar bloqueiam. */
    private val io = Executors.newSingleThreadExecutor()
    private val socket = SrtSocket()
    /** Bytes na fila para sair. */
    private val waiting = AtomicInteger()
    @Volatile private var up = false
    @Volatile private var closed = false

    val ready get() = up

    init {
        io.execute {
            runCatching {
                socket.setSockFlag(SockOpt.TRANSTYPE, Transtype.LIVE)
                socket.setSockFlag(SockOpt.PASSPHRASE, key)
                socket.setSockFlag(SockOpt.PAYLOADSIZE, PAYLOAD)
                socket.setSockFlag(SockOpt.LATENCY, LATENCY_MS)
                socket.setSockFlag(SockOpt.CONNTIMEO, 3000)
                // O ffmpeg do computador leva um instante para abrir a porta.
                Thread.sleep(300)
                socket.connect(host, port)
                up = true
            }.onFailure { down() }
        }
    }

    /** O quanto está por sair: o que espera aqui e o que o SRT ainda não teve confirmado. */
    fun queued(): Int = waiting.get() + runCatching { (socket.getSockFlag(SockOpt.SNDDATA) as Int) * PAYLOAD }.getOrDefault(0)

    fun send(frame: ByteArray, done: () -> Unit) {
        if (!up || closed) return
        waiting.addAndGet(frame.size)
        runCatching {
            io.execute {
                runCatching {
                    var at = 0
                    while (at < frame.size) {
                        val n = minOf(PAYLOAD, frame.size - at)
                        check(socket.send(frame, at, n) == n)
                        at += n
                    }
                    done()
                }.onFailure { down() }
                waiting.addAndGet(-frame.size)
            }
        }
    }

    private fun down() {
        up = false
        if (!closed) onDown(this)
    }

    fun close() {
        closed = true
        up = false
        runCatching {
            io.execute { runCatching { socket.close() } }
            io.shutdown()
        }
    }

    internal companion object {
        const val PAYLOAD = 1316
        const val LATENCY_MS = 120
    }
}

/** O caminho contrário: recebe o telão por SRT, no modo tela. Os avisos chegam na linha dele. */
internal class SrtScreen(
    host: String, port: Int, key: String,
    private val onUp: (SrtScreen) -> Unit, private val onFrame: (SrtScreen, ByteArray) -> Unit, private val onDown: (SrtScreen) -> Unit,
) {
    private val socket = SrtSocket()
    @Volatile private var closed = false
    @Volatile var wasUp = false
        private set

    init {
        kotlin.concurrent.thread(name = "lumen-tela-srt") {
            runCatching {
                socket.setSockFlag(SockOpt.TRANSTYPE, Transtype.LIVE)
                socket.setSockFlag(SockOpt.PASSPHRASE, key)
                socket.setSockFlag(SockOpt.PAYLOADSIZE, SrtLink.PAYLOAD)
                socket.setSockFlag(SockOpt.LATENCY, SrtLink.LATENCY_MS)
                socket.setSockFlag(SockOpt.CONNTIMEO, 3000)
                // O ffmpeg do computador leva um instante para abrir a porta.
                Thread.sleep(300)
                socket.connect(host, port)
                wasUp = true
                onUp(this)
                val split = ScreenSplitter()
                val buf = ByteArray(SrtLink.PAYLOAD)
                while (!closed) {
                    val n = socket.recv(buf, 0, buf.size)
                    if (n <= 0) break
                    split.add(buf, n).forEach { onFrame(this, it) }
                }
            }
            runCatching { socket.close() }
            if (!closed) onDown(this)
        }
    }

    fun close() {
        closed = true
        // Destrava quem espera a rede; fechar pode demorar, e quem chama está na linha da tela.
        kotlin.concurrent.thread { runCatching { socket.close() } }
    }
}
