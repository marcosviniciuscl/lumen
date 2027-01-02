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
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/** O vídeo ou a música no ar está num celular (este ou outro): o computador não tem o arquivo. */
val MediaRef.onPhone get() = file.startsWith("celular:")

/**
 * Projetar direto do celular: o arquivo fica aqui e o computador o lê pelo Wi-Fi (servidor HTTP do
 * Ktor). Vídeo e música são lidos enquanto tocam (avançar e voltar pedem só o pedaço que falta); a
 * foto o computador busca uma vez. Se o computador guarda uma cópia, o servidor fica aberto até ela
 * terminar, mesmo que o telão já tenha mudado.
 */
object PhoneVideo {
    /** O vídeo ou a música que está sendo entregue, para a tela e a notificação. */
    private val _current = MutableStateFlow<PhoneMedia?>(null)
    val current: StateFlow<PhoneMedia?> = _current.asStateFlow()

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val files = ConcurrentHashMap<String, Served>()
    private var server: EmbeddedServer<*, *>? = null
    /** Pedidos sendo atendidos agora. */
    private val busy = AtomicInteger()
    private var port = 0
    /** Espera o último pedido entrar no telão. */
    private var watch: Job? = null
    /** Fecha o servidor quando nada daqui estiver no ar nem sendo copiado. */
    private var keeper: Job? = null
    private var from: LumenClient? = null

    /** [otherwise]: o que fazer se não der para projetar daqui. */
    fun project(ctx: Context, client: LumenClient, file: PhoneMedia, otherwise: () -> Unit = {}) {
        val app = ctx.applicationContext
        watch?.cancel()
        keeper?.cancel()
        from = client
        // O computador corta nomes muito compridos; aqui o nome tem que ser o mesmo.
        val name = file.name.substringBeforeLast('.').take(120)
        watch = scope.launch {
            var refusedHere = false
            try {
                val photo = file.kind == "image"
                // O fim do caminho diz ao computador o formato, para ele guardar a cópia.
                val ext = file.name.substringAfterLast('.', "").lowercase().filter { it.isLetterOrDigit() }
                val path = "v/" + UUID.randomUUID().toString().replace("-", "") + if (ext.isEmpty()) "" else "/$ext"
                files[path] = served(app.contentResolver, file)
                val at = serve()
                if (!photo) {
                    _current.value = file
                    withContext(Dispatchers.Main) {
                        ContextCompat.startForegroundService(app, Intent(app, PhoneVideoService::class.java))
                    }
                }
                client.clearError()
                val refused = client.refusals.value
                val before = onAir(client.state.value, file.kind)?.file
                client.send(
                    cmd("show_remote", "kind" to file.kind, "source" to ":$at/$path", "name" to name, "duration_ms" to file.durationMs),
                )
                refusedHere = !entered(client, file.kind, name, before, refused)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                client.reportError("Copiando para o computador: ${e.message ?: "não deu para projetar direto"}")
                otherwise()
            }
            if (refusedHere) {
                client.reportError("Não deu para projetar direto: copiando para o computador")
                otherwise()
            }
            keep(app, client)
        }
    }

    /** O que está no telão (ou tocando), do tipo pedido. */
    private fun onAir(s: LiveState?, kind: String) = if (kind == "audio") s?.liveAudio else s?.liveMedia

    /**
     * Espera entrar no ar (pode depender da aprovação do computador). `false`: o computador recusou
     * (ou é uma versão sem esta função).
     */
    private suspend fun entered(client: LumenClient, kind: String, name: String, before: String?, refused: Int): Boolean =
        withTimeoutOrNull(WAIT_TO_START_MS) {
            combine(client.state, client.refusals) { s, n ->
                val m = onAir(s, kind)
                if (m != null && m.name == name && m.file != before && m.file.startsWith("celular")) true
                else if (n != refused) false
                else null
            }.first { it != null }
        } != false

    private fun keep(app: Context, client: LumenClient) {
        keeper?.cancel()
        keeper = scope.launch {
            // Fora do ar e sem ninguém pedindo há um tempo (a cópia tenta de novo a cada 3 s).
            var quiet = 0
            while (quiet < QUIET_SECONDS) {
                delay(1000)
                val s = client.state.value
                val off = s != null && s.liveMedia?.onPhone != true && s.liveAudio?.onPhone != true
                quiet = if (off && busy.get() == 0) quiet + 1 else 0
            }
            finish(app)
        }
    }

    /** Para de entregar e tira do ar o que está sendo lido daqui. */
    fun stop(ctx: Context) {
        watch?.cancel()
        keeper?.cancel()
        from?.let {
            if (it.state.value?.liveMedia?.onPhone == true) it.send(cmd("clear_media"))
            if (it.state.value?.liveAudio?.onPhone == true) it.send(cmd("stop_audio"))
        }
        scope.launch { finish(ctx.applicationContext) }
    }

    private fun finish(app: Context) {
        _current.value = null
        server?.stop(0, 500)
        server = null
        files.clear()
        app.stopService(Intent(app, PhoneVideoService::class.java))
    }

    private suspend fun served(resolver: ContentResolver, file: PhoneMedia): Served = withContext(Dispatchers.IO) {
        val size = resolver.openFileDescriptor(file.uri, "r")?.use { it.statSize } ?: -1
        require(size > 0) { "o arquivo não abriu" }
        val usual = when (file.kind) {
            "image" -> "image/jpeg"
            "audio" -> "audio/mpeg"
            else -> "video/mp4"
        }
        Served(resolver.getType(file.uri) ?: usual, size) {
            ParcelFileDescriptor.AutoCloseInputStream(resolver.openFileDescriptor(file.uri, "r") ?: error("o arquivo não abriu"))
        }
    }

    /** Abre o servidor, se preciso, e devolve a porta. */
    private suspend fun serve(): Int {
        if (server == null) {
            val s = mediaServer(busy) { files[it] }
            s.start(wait = false)
            port = s.engine.resolvedConnectors().first().port
            server = s
        }
        return port
    }

    private const val WAIT_TO_START_MS = 10 * 60_000L
    private const val QUIET_SECONDS = 10
}

/** Um arquivo que o servidor entrega. */
internal class Served(val type: String, val size: Long, val open: () -> FileInputStream)

/** Servidor, numa porta livre, que entrega os arquivos que [find] conhece pelo caminho. */
internal fun mediaServer(busy: AtomicInteger = AtomicInteger(), find: (String) -> Served?): EmbeddedServer<*, *> =
    embeddedServer(CIO, port = 0, host = "0.0.0.0") {
        install(PartialContent)
        install(AutoHeadResponse)
        routing {
            get("/{path...}") {
                val file = find(call.parameters.getAll("path").orEmpty().joinToString("/"))
                if (file == null) {
                    call.respond(HttpStatusCode.NotFound)
                } else {
                    val type = runCatching { ContentType.parse(file.type) }.getOrDefault(ContentType.Application.OctetStream)
                    busy.incrementAndGet()
                    try {
                        call.respond(FileContent(file.size, type, file.open))
                    } finally {
                        busy.decrementAndGet()
                    }
                }
            }
        }
    }

/** Um arquivo da galeria, inteiro ou só o pedaço pedido. */
private class FileContent(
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
            .createNotificationChannel(NotificationChannel(CHANNEL, "Mídia no telão", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 1, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 2, Intent(this, PhoneVideoService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.stat_sys_upload)
            .setContentTitle("Tocando deste celular")
            .setContentText("Fique no Wi-Fi até acabar.")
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
