package app.lumen.remote

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.ParcelFileDescriptor
import android.os.PowerManager
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import io.ktor.http.ContentType
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.OutgoingContent
import io.ktor.server.application.install
import io.ktor.server.cio.CIO
import io.ktor.server.engine.EmbeddedServer
import io.ktor.server.engine.embeddedServer
import io.ktor.server.plugins.autohead.AutoHeadResponse
import io.ktor.server.plugins.partialcontent.PartialContent
import io.ktor.server.response.respond
import io.ktor.server.routing.get
import io.ktor.server.routing.routing
import io.ktor.utils.io.ByteReadChannel
import io.ktor.utils.io.jvm.javaio.toByteReadChannel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.io.FileInputStream
import java.io.InputStream
import java.util.UUID

/** O vídeo no ar está num celular (este ou outro): o computador não tem o arquivo. */
val MediaRef.onPhone get() = file.startsWith("celular:")

/**
 * Projetar direto do celular: o vídeo fica aqui e o computador o lê pelo Wi-Fi enquanto toca
 * (servidor HTTP do Ktor; avançar e voltar pedem só o pedaço que falta). Um vídeo por vez.
 */
object PhoneVideo {
    /** O que está sendo entregue, para a tela e a notificação. */
    private val _current = MutableStateFlow<PhoneMedia?>(null)
    val current: StateFlow<PhoneMedia?> = _current.asStateFlow()

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var server: EmbeddedServer<*, *>? = null
    private var watch: Job? = null
    private var from: LumenClient? = null

    /** [otherwise]: o que fazer se não der para projetar daqui. */
    fun project(ctx: Context, client: LumenClient, file: PhoneMedia, otherwise: () -> Unit = {}) {
        val app = ctx.applicationContext
        watch?.cancel()
        from = client
        // O computador corta nomes muito compridos; aqui o nome tem que ser o mesmo.
        val name = file.name.substringBeforeLast('.').take(80)
        watch = scope.launch {
            try {
                val path = "v/" + UUID.randomUUID().toString().replace("-", "")
                val port = serve(app.contentResolver, file, path)
                _current.value = file
                withContext(Dispatchers.Main) {
                    ContextCompat.startForegroundService(app, Intent(app, PhoneVideoService::class.java))
                }
                client.clearError()
                val refused = client.refusals.value
                client.send(
                    cmd("show_remote", "source" to ":$port/$path", "name" to name, "duration_ms" to file.durationMs),
                )
                val entered = untilOver(client, name, refused)
                finish(app)
                if (entered == false) {
                    client.reportError("Não deu para projetar direto: copiando para o computador")
                    otherwise()
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                client.reportError("Copiando para o computador: ${e.message ?: "não deu para projetar direto"}")
                finish(app)
                otherwise()
            }
        }
    }

    /**
     * Espera entrar no telão (pode esperar a aprovação do computador) e depois sair dele.
     * `false`: o computador recusou; `null`: não entrou a tempo.
     */
    private suspend fun untilOver(client: LumenClient, name: String, refused: Int): Boolean? {
        fun here(s: LiveState?) = s?.liveMedia?.let { it.onPhone && it.name == name } == true
        // Uma recusa antes de entrar: o computador não quis (ou é uma versão sem esta função).
        val entered = withTimeoutOrNull(WAIT_TO_START_MS) {
            combine(client.state, client.refusals) { s, n -> if (here(s)) true else if (n != refused) false else null }.first { it != null }
        }
        if (entered != true) return entered
        client.state.first { it != null && !here(it) }
        // A última parte ainda pode estar indo (a troca com fade).
        delay(2000)
        return true
    }

    /** Para de entregar e tira o vídeo do telão. */
    fun stop(ctx: Context) {
        watch?.cancel()
        from?.let { if (it.state.value?.liveMedia?.onPhone == true) it.send(cmd("clear_media")) }
        scope.launch { finish(ctx.applicationContext) }
    }

    private fun finish(app: Context) {
        _current.value = null
        server?.stop(0, 500)
        server = null
        app.stopService(Intent(app, PhoneVideoService::class.java))
    }

    /** Abre o servidor com este vídeo e devolve a porta. */
    private suspend fun serve(resolver: ContentResolver, file: PhoneMedia, path: String): Int {
        server?.stop(0, 500)
        val (type, size) = withContext(Dispatchers.IO) {
            val size = resolver.openFileDescriptor(file.uri, "r")?.use { it.statSize } ?: -1
            (resolver.getType(file.uri) ?: "video/mp4") to size
        }
        require(size > 0) { "o arquivo não abriu" }
        val s = videoServer(path, type, size) {
            ParcelFileDescriptor.AutoCloseInputStream(resolver.openFileDescriptor(file.uri, "r") ?: error("o arquivo não abriu"))
        }
        s.start(wait = false)
        server = s
        return s.engine.resolvedConnectors().first().port
    }

    private const val WAIT_TO_START_MS = 10 * 60_000L
}

/** Servidor com um arquivo só, no caminho [path], numa porta livre. */
internal fun videoServer(path: String, type: String, size: Long, open: () -> FileInputStream): EmbeddedServer<*, *> {
    val kind = runCatching { ContentType.parse(type) }.getOrDefault(ContentType.Video.MP4)
    return embeddedServer(CIO, port = 0, host = "0.0.0.0") {
        install(PartialContent)
        install(AutoHeadResponse)
        routing {
            get("/$path") { call.respond(VideoContent(size, kind, open)) }
        }
    }
}

/** Um arquivo da galeria, inteiro ou só o pedaço pedido. */
private class VideoContent(
    private val size: Long,
    override val contentType: ContentType,
    private val open: () -> FileInputStream,
) : OutgoingContent.ReadChannelContent() {
    override val contentLength get() = size
    override val status get() = HttpStatusCode.OK

    override fun readFrom(): ByteReadChannel = readFrom(0L until size)

    override fun readFrom(range: LongRange): ByteReadChannel {
        val input = open()
        input.channel.position(range.first)
        return Part(input, range.last - range.first + 1).toByteReadChannel(Dispatchers.IO)
    }
}

/** Só os próximos [left] bytes de um arquivo. */
internal class Part(private val from: FileInputStream, private var left: Long) : InputStream() {
    override fun read(): Int {
        if (left <= 0) return -1
        return from.read().also { if (it >= 0) left-- }
    }

    override fun read(b: ByteArray, off: Int, len: Int): Int {
        if (len == 0) return 0
        if (left <= 0) return -1
        return from.read(b, off, minOf(len.toLong(), left).toInt()).also { if (it > 0) left -= it }
    }

    override fun close() = from.close()
}

/** Mantém o Wi-Fi e o app acordados, com a tela apagada, enquanto o vídeo é lido daqui. */
class PhoneVideoService : Service() {
    private var wifi: WifiManager.WifiLock? = null
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) {
            PhoneVideo.stop(this)
            return START_NOT_STICKY
        }
        val type = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0
        ServiceCompat.startForeground(this, NOTE_ID, note(), type)
        if (wifi == null) {
            @Suppress("DEPRECATION")
            val mode = if (Build.VERSION.SDK_INT >= 29) WifiManager.WIFI_MODE_FULL_LOW_LATENCY else WifiManager.WIFI_MODE_FULL_HIGH_PERF
            wifi = (applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager)
                .createWifiLock(mode, "lumen:video").apply { setReferenceCounted(false); acquire() }
            awake = (getSystemService(Context.POWER_SERVICE) as PowerManager)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "lumen:video").apply { setReferenceCounted(false); acquire(MAX_MS) }
        }
        return START_NOT_STICKY
    }

    private fun note(): Notification {
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(CHANNEL, "Vídeo no telão", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 1, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 2, Intent(this, PhoneVideoService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.stat_sys_upload)
            .setContentTitle("Vídeo deste celular no telão")
            .setContentText("Fique no Wi-Fi até ele acabar.")
            .setContentIntent(open)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, "Parar de enviar", stop).build())
            .build()
    }

    override fun onDestroy() {
        wifi?.release()
        awake?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    private companion object {
        const val CHANNEL = "video"
        const val NOTE_ID = 71
        const val STOP = "app.lumen.remote.STOP_VIDEO"
        const val MAX_MS = 4 * 60 * 60_000L
    }
}
