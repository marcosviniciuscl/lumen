package app.lumen.remote

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import androidx.camera.core.ImageProxy
import java.nio.ByteBuffer
import kotlin.concurrent.thread

/**
 * Comprime a câmera em H.264 pelo chip do celular (MediaCodec). [onFrame] recebe cada quadro pronto,
 * noutra thread; os que abrem sozinhos já vêm com o cabeçalho (SPS e PPS).
 */
class CameraEncoder(
    val width: Int,
    val height: Int,
    val rotation: Int,
    val bitrate: Int,
    fps: Int,
    private val onFrame: (ByteArray) -> Unit,
) {
    private val codec = MediaCodec.createEncoderByType(MIME)
    @Volatile private var running = true
    private var queued = 0
    @Volatile private var ready = 0
    @Volatile private var broken = false
    private val reader: Thread

    /** O chip não está entregando nada (ou deu erro). */
    val failed get() = broken || (ready == 0 && queued > 60)

    init {
        try {
            codec.configure(format(fps), null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            codec.start()
        } catch (e: Exception) {
            codec.release()
            throw e
        }
        reader = thread(name = "camera-h264") { runCatching { read() }.onFailure { broken = true } }
    }

    private fun format(fps: Int) = MediaFormat.createVideoFormat(MIME, width, height).apply {
        setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
        setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
        setInteger(MediaFormat.KEY_FRAME_RATE, fps)
        // Um quadro inteiro por segundo: quem atrasou ou acabou de chegar não espera mais que isso.
        setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
        setInteger(MediaFormat.KEY_PRIORITY, 0)
        setInteger(MediaFormat.KEY_LATENCY, 1)
        val caps = codec.codecInfo.getCapabilitiesForType(MIME).encoderCapabilities
        // Tamanho constante: sem picos que entopem o Wi-Fi.
        if (caps.isBitrateModeSupported(MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR)) {
            setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_CBR)
        }
    }

    /** Põe um quadro para comprimir. `false` = o chip está ocupado e este ficou de fora. */
    fun encode(image: ImageProxy): Boolean {
        val i = codec.dequeueInputBuffer(5_000)
        if (i < 0) return false
        val size = codec.getInputBuffer(i)?.capacity() ?: 0
        val to = codec.getInputImage(i) ?: error("o chip não aceita a imagem da câmera")
        for (p in 0..2) {
            val from = image.planes[p]
            val dest = to.planes[p]
            val half = if (p == 0) 1 else 2
            copyPlane(
                from.buffer, from.rowStride, from.pixelStride, dest.buffer, dest.rowStride, dest.pixelStride, width / half, height / half,
            )
        }
        codec.queueInputBuffer(i, 0, size, image.imageInfo.timestamp / 1000, 0)
        queued++
        return true
    }

    private fun read() {
        val info = MediaCodec.BufferInfo()
        var header = ByteArray(0)
        while (running) {
            val i = codec.dequeueOutputBuffer(info, 20_000)
            if (i < 0) continue
            val bytes = ByteArray(info.size)
            codec.getOutputBuffer(i)?.apply { position(info.offset); get(bytes) }
            codec.releaseOutputBuffer(i, false)
            when {
                info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0 -> header = bytes
                bytes.isNotEmpty() -> {
                    ready++
                    onFrame(if (info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0) header + bytes else bytes)
                }
            }
        }
    }

    fun close() {
        running = false
        runCatching { reader.join(500) }
        runCatching { codec.stop() }
        codec.release()
    }

    private companion object {
        const val MIME = MediaFormat.MIMETYPE_VIDEO_AVC
    }
}

/**
 * Copia um plano de cor. Cada aparelho guarda as cores de um jeito (juntas ou separadas, com sobra no
 * fim da linha): lê e grava só os pontos deste plano.
 */
internal fun copyPlane(
    from: ByteBuffer, fromRow: Int, fromStep: Int, to: ByteBuffer, toRow: Int, toStep: Int, width: Int, height: Int,
) {
    val src = from.duplicate()
    val dst = to.duplicate()
    val read = (width - 1) * fromStep + 1
    val write = (width - 1) * toStep + 1
    val a = ByteArray(read)
    val b = if (fromStep == 1 && toStep == 1) a else ByteArray(write)
    for (y in 0 until height) {
        src.position(y * fromRow)
        src.get(a)
        if (b !== a) {
            // O outro plano mora no meio deste: fica como está.
            if (toStep != 1) {
                dst.position(y * toRow)
                dst.get(b)
            }
            var s = 0
            var d = 0
            while (s < read) {
                b[d] = a[s]
                s += fromStep
                d += toStep
            }
        }
        dst.position(y * toRow)
        dst.put(b)
    }
}
