package app.lumen.remote

import android.content.Context
import androidx.camera.core.ImageProxy
import org.webrtc.DataChannel
import org.webrtc.DefaultVideoDecoderFactory
import org.webrtc.DefaultVideoEncoderFactory
import org.webrtc.EglBase
import org.webrtc.IceCandidate
import org.webrtc.JavaI420Buffer
import org.webrtc.MediaConstraints
import org.webrtc.MediaStream
import org.webrtc.MediaStreamTrack
import org.webrtc.PeerConnection
import org.webrtc.PeerConnectionFactory
import org.webrtc.RtpTransceiver
import org.webrtc.SdpObserver
import org.webrtc.SessionDescription
import org.webrtc.VideoFrame
import org.webrtc.VideoSink
import org.webrtc.VideoTrack

/** A fábrica do WebRTC carrega o código nativo: uma só, no primeiro uso. */
internal object Rtc {
    private var factory: PeerConnectionFactory? = null
    val egl: EglBase.Context by lazy { EglBase.create().eglBaseContext }

    @Synchronized
    fun factory(context: Context): PeerConnectionFactory = factory ?: run {
        PeerConnectionFactory.initialize(PeerConnectionFactory.InitializationOptions.builder(context).createInitializationOptions())
        PeerConnectionFactory.builder()
            .setVideoEncoderFactory(DefaultVideoEncoderFactory(egl, true, true))
            .setVideoDecoderFactory(DefaultVideoDecoderFactory(egl))
            .createPeerConnectionFactory()
            .also { factory = it }
    }
}

/**
 * Manda a câmera ao computador por WebRTC, direto na rede local. O próprio WebRTC comprime, baixa a
 * qualidade quando a rede piora e cifra. [onOffer] recebe a oferta, que vai pelo WebSocket.
 */
internal class RtcLink(context: Context, maxBitrate: Int, fps: Int, private val onOffer: (String) -> Unit, private val onDown: (RtcLink) -> Unit) {
    private val factory = Rtc.factory(context)
    private val source = factory.createVideoSource(false)
    private val track = factory.createVideoTrack("camera", source)
    private val lock = Any()
    private var closed = false
    private val born = System.currentTimeMillis()
    @Volatile private var connected = false

    /** Quadros por segundo comprimidos e se a rede está segurando a qualidade. */
    @Volatile var fps = 0
        private set
    @Volatile var limited = false
        private set
    private var encoded = 0L
    private var bytes = 0L
    @Volatile var kbps = 0
        private set

    /** Já esteve ligada, ou ainda está no prazo de ligar. */
    val wasConnected get() = connected
    val givenUp get() = !connected && System.currentTimeMillis() - born > 8000

    private val pc: PeerConnection = checkNotNull(
        factory.createPeerConnection(PeerConnection.RTCConfiguration(emptyList()), object : Watcher() {
            override fun onConnectionChange(state: PeerConnection.PeerConnectionState) {
                if (state == PeerConnection.PeerConnectionState.CONNECTED) connected = true
                if (state == PeerConnection.PeerConnectionState.FAILED) onDown(this@RtcLink)
            }
        }),
    )

    init {
        source.capturerObserver.onCapturerStarted(true)
        val transceiver = pc.addTransceiver(track, RtpTransceiver.RtpTransceiverInit(RtpTransceiver.RtpTransceiverDirection.SEND_ONLY))
        // H.264 primeiro (o chip do celular); sem ele, VP8.
        val codecs = factory.getRtpSenderCapabilities(MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO).codecs
        runCatching { transceiver.setCodecPreferences(codecs.filter { it.name != "VP9" && it.name != "AV1" }.sortedBy { if (it.name == "H264") 0 else 1 }) }
        limit(maxBitrate, fps)
        pc.createOffer(object : Sdp() {
            override fun onCreateSuccess(sdp: SessionDescription) {
                // Sem a marca de orientação, o próprio celular manda a imagem em pé.
                val upright = sdp.description.lineSequence().filterNot { "urn:3gpp:video-orientation" in it }.joinToString("\n")
                pc.setLocalDescription(object : Sdp() {
                    override fun onSetSuccess() = onOffer(upright)
                }, SessionDescription(sdp.type, upright))
            }
        }, MediaConstraints())
    }

    fun answer(sdp: String) = pc.setRemoteDescription(Sdp(), SessionDescription(SessionDescription.Type.ANSWER, sdp))

    /** O teto da qualidade escolhida. */
    fun limit(maxBitrate: Int, maxFps: Int) {
        val sender = pc.senders.firstOrNull() ?: return
        val p = sender.parameters
        val e = p.encodings.firstOrNull() ?: return
        if (e.maxBitrateBps == maxBitrate && e.maxFramerate == maxFps) return
        e.maxBitrateBps = maxBitrate
        e.maxFramerate = maxFps
        sender.parameters = p
    }

    fun send(img: ImageProxy) = synchronized(lock) {
        if (closed) return@synchronized
        val w = img.width and 1.inv()
        val h = img.height and 1.inv()
        val buffer = JavaI420Buffer.allocate(w, h)
        val to = listOf(buffer.dataY to buffer.strideY, buffer.dataU to buffer.strideU, buffer.dataV to buffer.strideV)
        for (p in 0..2) {
            val from = img.planes[p]
            val half = if (p == 0) 1 else 2
            copyPlane(from.buffer, from.rowStride, from.pixelStride, to[p].first, to[p].second, 1, w / half, h / half)
        }
        val frame = VideoFrame(buffer, img.imageInfo.rotationDegrees, img.imageInfo.timestamp)
        source.capturerObserver.onFrameCaptured(frame)
        frame.release()
    }

    /** Uma vez por segundo. */
    fun measure() = synchronized(lock) {
        if (closed) return@synchronized
        pc.getStats { report ->
            val out = report.statsMap.values.firstOrNull { it.type == "outbound-rtp" } ?: return@getStats
            val now = (out.members["framesEncoded"] as? Number)?.toLong() ?: 0L
            fps = (now - encoded).toInt().coerceIn(0, 60)
            encoded = now
            val sent = (out.members["bytesSent"] as? Number)?.toLong() ?: 0L
            kbps = ((sent - bytes).coerceAtLeast(0) * 8 / 1000).toInt()
            bytes = sent
            limited = out.members["qualityLimitationReason"] == "bandwidth"
        }
    }

    fun close() = synchronized(lock) {
        if (closed) return@synchronized
        closed = true
        runCatching {
            pc.dispose()
            track.dispose()
            source.dispose()
        }
        Unit
    }

}

private open class Sdp : SdpObserver {
    override fun onCreateSuccess(sdp: SessionDescription) {}
    override fun onSetSuccess() {}
    override fun onCreateFailure(error: String) {}
    override fun onSetFailure(error: String) {}
}

/** O caminho contrário: recebe o telão por WebRTC, no modo tela. O player é o do próprio WebRTC. */
internal class RtcScreen(
    context: Context, private val onOffer: (RtcScreen, String) -> Unit, private val onUp: (RtcScreen) -> Unit,
    private val onSize: (RtcScreen, Int) -> Unit, private val onDown: (RtcScreen) -> Unit,
) {
    private val lock = Any()
    private var closed = false
    private var track: VideoTrack? = null
    private var to: VideoSink? = null
    private var height = 0
    @Volatile var wasUp = false
        private set
    private val sink = VideoSink { frame ->
        if (frame.rotatedHeight != height) {
            height = frame.rotatedHeight
            onSize(this, height)
        }
        to?.onFrame(frame)
    }

    private val pc: PeerConnection = checkNotNull(
        Rtc.factory(context).createPeerConnection(PeerConnection.RTCConfiguration(emptyList()), object : Watcher() {
            override fun onConnectionChange(state: PeerConnection.PeerConnectionState) {
                if (state == PeerConnection.PeerConnectionState.CONNECTED) { wasUp = true; onUp(this@RtcScreen) }
                if (state == PeerConnection.PeerConnectionState.FAILED) onDown(this@RtcScreen)
            }

            override fun onTrack(transceiver: RtpTransceiver) {
                track = (transceiver.receiver.track() as? VideoTrack)?.also { it.addSink(sink) }
            }
        }),
    )

    init {
        pc.addTransceiver(MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO, RtpTransceiver.RtpTransceiverInit(RtpTransceiver.RtpTransceiverDirection.RECV_ONLY))
        pc.createOffer(object : Sdp() {
            override fun onCreateSuccess(sdp: SessionDescription) = pc.setLocalDescription(object : Sdp() {
                override fun onSetSuccess() = onOffer(this@RtcScreen, sdp.description)
            }, sdp)
        }, MediaConstraints())
    }

    fun answer(sdp: String) = pc.setRemoteDescription(Sdp(), SessionDescription(SessionDescription.Type.ANSWER, sdp))

    /** Onde desenhar. */
    fun show(renderer: VideoSink?) { to = renderer }

    fun close() = synchronized(lock) {
        if (closed) return@synchronized
        closed = true
        to = null
        // Fechar espera as linhas do WebRTC, que podem estar esperando quem chama.
        kotlin.concurrent.thread { runCatching { pc.dispose() } }
        Unit
    }
}

/** Os avisos da ligação que não interessam. */
private open class Watcher : PeerConnection.Observer {
    override fun onSignalingChange(state: PeerConnection.SignalingState) {}
    override fun onIceConnectionChange(state: PeerConnection.IceConnectionState) {}
    override fun onIceConnectionReceivingChange(receiving: Boolean) {}
    override fun onIceGatheringChange(state: PeerConnection.IceGatheringState) {}
    override fun onIceCandidate(candidate: IceCandidate) {}
    override fun onIceCandidatesRemoved(candidates: Array<out IceCandidate>) {}
    override fun onAddStream(stream: MediaStream) {}
    override fun onRemoveStream(stream: MediaStream) {}
    override fun onDataChannel(channel: DataChannel) {}
    override fun onRenegotiationNeeded() {}
}
