package app.lumen.remote

import android.os.SystemClock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/**
 * Conexão com o Lumen do computador (WebSocket em /ws, porta 7070).
 * Recebe o estado ao vivo a cada mudança, manda comandos, faz consultas
 * (músicas, Bíblia, mídia) e acerta o relógio para a barra do vídeo andar
 * certo. Se a rede cair, tenta de novo sozinho; se o computador mudou de IP, quem o acha é o
 * [AppModel], que cria outra conexão.
 */
/** A porta do cabo USB, a mesma de `PHONE_PORT` no Lumen. */
private const val USB_PORT = 47811

class LumenClient(
    val host: Host,
    /** Autorizações guardadas que podem valer neste computador, na ordem de tentar. */
    private val tokens: (Host) -> List<String> = { emptyList() },
    /** O computador aceitou este aparelho: quem ele é e a autorização que valeu (nulo = não pede). */
    private val onAuthorized: (Host, String?) -> Unit = { _, _ -> },
    /** Função deste aparelho da última vez (até o computador dizer a de agora). */
    lastRole: String? = null,
    /** O computador disse a função (ao conectar e quando ela muda lá). */
    private val onRole: (String?) -> Unit = {},
) {
    enum class Status { Connecting, Online, Offline }

    /** Autorização deste aparelho (pareamento). */
    @Volatile var token: String? = tokens(host).firstOrNull()
        private set
    /** As que este computador recusou. */
    private val refused = mutableSetOf<String>()

    /** O computador como ele se apresenta (nome e identificação; o endereço é o [host]). */
    @Volatile var computer: Host = host
        private set

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val http = OkHttpClient.Builder()
        .pingInterval(15, TimeUnit.SECONDS)
        .connectTimeout(5, TimeUnit.SECONDS)
        .build()

    private val _state = MutableStateFlow<LiveState?>(null)
    val state: StateFlow<LiveState?> = _state.asStateFlow()
    private val _status = MutableStateFlow(Status.Connecting)
    val status: StateFlow<Status> = _status.asStateFlow()
    private val _outputs = MutableStateFlow<List<OutputConfig>>(emptyList())
    val outputs: StateFlow<List<OutputConfig>> = _outputs.asStateFlow()
    private val _general = MutableStateFlow(GeneralSettings())
    val general: StateFlow<GeneralSettings> = _general.asStateFlow()
    /** O computador exige código e este aparelho ainda não está pareado. */
    private val _needsPin = MutableStateFlow(false)
    val needsPin: StateFlow<Boolean> = _needsPin.asStateFlow()
    private val _pairError = MutableStateFlow<String?>(null)
    val pairError: StateFlow<String?> = _pairError.asStateFlow()
    private val _errors = MutableStateFlow<String?>(null)
    val errors: StateFlow<String?> = _errors.asStateFlow()
    /** Quantas vezes o computador recusou um pedido (para saber se recusou o de agora). */
    private val _refusals = MutableStateFlow(0)
    val refusals: StateFlow<Int> = _refusals.asStateFlow()
    /** Avisos do computador que não são erro (ex.: "Enviado. Vai ao ar quando o computador aprovar."). */
    private val _notices = MutableStateFlow<String?>(null)
    val notices: StateFlow<String?> = _notices.asStateFlow()
    /** Função deste aparelho, definida no computador (admin, operator, musician, preacher, display, camera). */
    private val _role = MutableStateFlow(lastRole)
    val role: StateFlow<String?> = _role.asStateFlow()

    private val _rtt = MutableStateFlow<Long?>(null)
    /** Atraso da conexão (ida e volta, ms), para o selo "● 8 ms". */
    val rtt: StateFlow<Long?> = _rtt.asStateFlow()

    /** Diferença do relógio do computador para o do celular (ms). */
    @Volatile var clockOffset = 0L
        private set
    private var bestRtt = Long.MAX_VALUE

    private var ws: WebSocket? = null
    private var closed = false
    /** Conta as conexões abertas: o que chega de uma que já foi trocada é ignorado. */
    @Volatile private var current = 0
    /** App em segundo plano: conexão fechada até ele voltar ([pauseSoon], [resume]). */
    private val _paused = MutableStateFlow(false)
    val paused: StateFlow<Boolean> = _paused.asStateFlow()
    private var pauseJob: Job? = null
    private var retry = 500L
    private var pingJob: Job? = null
    private var fresh = true
    private val nextId = AtomicLong(1)
    private val pending = ConcurrentHashMap<Long, CompletableDeferred<JsonElement>>()

    /** Agora, no relógio do computador. */
    fun now(): Long = System.currentTimeMillis() + clockOffset

    fun connect() {
        closed = false
        open()
    }

    fun close() {
        closed = true
        current++
        pauseJob?.cancel()
        uploads.close()
        pingJob?.cancel()
        ws?.close(1000, null)
        scope.launch { http.dispatcher.executorService.shutdown() }
    }

    /**
     * O app foi para segundo plano: fecha a conexão daqui a 30 s (trocar de app rapidinho não
     * derruba). Fechada, não gasta bateria nem rede, e o celular não fica "conecta e cai" quando
     * o Android corta a rede de quem está em segundo plano.
     */
    fun pauseSoon() {
        if (closed) return
        pauseJob?.cancel()
        pauseJob = scope.launch {
            delay(30_000)
            _paused.value = true
            pingJob?.cancel()
            ws?.close(1000, null)
        }
    }

    /** O app voltou para a tela: reconecta na hora (se tinha fechado). */
    fun resume() {
        pauseJob?.cancel()
        pauseJob = null
        if (!_paused.value) return
        _paused.value = false
        if (!closed) { retry = 500; open() }
    }

    private fun open() {
        _status.value = Status.Connecting
        val q = token?.let { "?token=" + enc(it) } ?: ""
        val req = Request.Builder().url("ws://${host.address}:${host.port}/ws$q").build()
        val mine = ++current
        ws = http.newWebSocket(req, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                if (mine != current) return
                retry = 500
                fresh = true
                bestRtt = Long.MAX_VALUE
                _status.value = Status.Online
                pingJob?.cancel()
                pingJob = scope.launch {
                    repeat(5) { ping(); delay(300) }
                    while (true) { delay(10_000); ping() }
                }
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                if (mine == current) handle(text)
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                if (mine == current) dropped()
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                if (mine == current) dropped()
            }
        })
    }

    private fun dropped() {
        pingJob?.cancel()
        pending.values.forEach { it.completeExceptionally(IllegalStateException("Sem conexão com o Lumen")) }
        pending.clear()
        if (closed || _paused.value) return
        _status.value = Status.Offline
        scope.launch {
            delay(retry)
            retry = minOf(retry * 2, 5000)
            if (!closed && !_paused.value) open()
        }
    }

    private fun ping() {
        ws?.send(buildJsonObject {
            put("type", "ping")
            put("t", SystemClock.elapsedRealtimeNanos() / 1e6)
        }.toString())
    }

    private fun handle(text: String) {
        val msg = runCatching { LumenJson.parseToJsonElement(text).jsonObject }.getOrNull() ?: return
        when (msg["type"]?.jsonPrimitive?.content) {
            "hello" -> computer = msg.computerAt(host)
            "state" -> {
                val s = runCatching { LumenJson.decodeFromJsonElement<LiveState>(msg["state"]!!) }.getOrNull() ?: return
                val cur = _state.value
                // Reconectou: o Lumen pode ter reiniciado (revisão recomeça).
                if (fresh || cur == null || s.revision >= cur.revision) _state.value = s
                fresh = false
            }
            "settings" -> {
                msg["outputs"]?.let { o ->
                    runCatching { LumenJson.decodeFromJsonElement<List<OutputConfig>>(o) }.onSuccess { _outputs.value = it }
                }
                msg["general"]?.let { g ->
                    runCatching { LumenJson.decodeFromJsonElement<GeneralSettings>(g) }.onSuccess { _general.value = it }
                }
            }
            "pong" -> {
                val t = msg["t"]!!.jsonPrimitive.content.toDouble()
                val rtt = (SystemClock.elapsedRealtimeNanos() / 1e6 - t).toLong()
                val serverNow = msg["now_ms"]!!.jsonPrimitive.long
                _rtt.value = rtt
                if (rtt <= bestRtt) {
                    bestRtt = rtt
                    clockOffset = serverNow + rtt / 2 - System.currentTimeMillis()
                }
            }
            "reply" -> {
                val id = msg["id"]!!.jsonPrimitive.long
                val d = pending.remove(id) ?: return
                val err = msg["error"]?.jsonPrimitive?.content
                if (err != null) d.completeExceptionally(LumenException(err)) else d.complete(msg["result"] ?: JsonPrimitive(""))
            }
            "auth" -> {
                val required = msg["required"]?.jsonPrimitive?.content == "true"
                val paired = msg["paired"]?.jsonPrimitive?.content == "true"
                if (required && !paired) {
                    // Outra autorização guardada pode valer (o computador mudou de IP): só pede
                    // o código quando nenhuma serve.
                    token?.let { refused += it }
                    val next = tokens(computer).firstOrNull { it !in refused }
                    if (next != null) {
                        token = next
                        val old = ws
                        open()
                        old?.close(1000, null)
                        return
                    }
                } else {
                    onAuthorized(computer, token.takeIf { required })
                }
                _needsPin.value = required && !paired
                _role.value = msg["role"]?.jsonPrimitive?.contentOrNull
                onRole(_role.value)
            }
            "notice" -> _notices.value = msg["text"]?.jsonPrimitive?.content
            "paired" -> {
                // Logo depois vem o `auth`, que guarda a autorização nova.
                token = msg["token"]!!.jsonPrimitive.content
                _pairError.value = null
            }
            "pair_failed" -> _pairError.value = msg["message"]?.jsonPrimitive?.content
            "error" -> if (!_needsPin.value) {
                _errors.value = msg["message"]?.jsonPrimitive?.content
                _refusals.value += 1
            }
        }
    }

    /** Tem um Lumen respondendo em [h]? Diz quem é; nulo = ninguém respondeu. */
    suspend fun whoIs(h: Host): Host? = kotlinx.coroutines.withContext(Dispatchers.IO) {
        runCatching {
            http.newCall(Request.Builder().url("${h.base}/info").build()).execute().use { r ->
                if (r.isSuccessful) LumenJson.parseToJsonElement(r.body!!.string()).jsonObject.computerAt(h) else null
            }
        }.getOrNull()
    }

    /** Manda o código mostrado no computador. */
    /** [camera]: entra como "Só câmera" (celular emprestado); mais acesso, só pelo computador. */
    fun pair(pin: String, deviceName: String, camera: Boolean = false) {
        _pairError.value = null
        val ok = ws?.send(buildJsonObject {
            put("type", "pair")
            put("pin", pin)
            put("name", deviceName)
            if (camera) put("camera", true)
        }.toString()) == true
        if (!ok) _pairError.value = "Sem conexão com o Lumen"
    }

    fun reportError(message: String) {
        _errors.value = message
    }

    fun clearError() {
        _errors.value = null
    }

    fun clearNotice() {
        _notices.value = null
    }

    /** Manda um comando (ex.: `cmd("next")`). */
    fun send(command: JsonObject) {
        if (ws?.send(command.toString()) != true) _errors.value = "Sem conexão com o Lumen"
    }

    /** Consulta com resposta. */
    suspend fun request(method: String, params: JsonObject = JsonObject(emptyMap())): JsonElement {
        val id = nextId.getAndIncrement()
        val d = CompletableDeferred<JsonElement>()
        pending[id] = d
        val sent = ws?.send(buildJsonObject {
            put("type", "request")
            put("id", id)
            put("method", method)
            put("params", params)
        }.toString()) == true
        if (!sent) {
            pending.remove(id)
            throw LumenException("Sem conexão com o Lumen")
        }
        return withTimeout(8000) { d.await() }
    }

    suspend inline fun <reified T> query(method: String, params: JsonObject = JsonObject(emptyMap())): T =
        LumenJson.decodeFromJsonElement(request(method, params))

    /**
     * Adiciona um item ao culto e já projeta. Se o computador vai reaproveitar um que já está lá
     * ([reusedItem]: projetado na hora não duplica), projeta esse; senão espera o novo aparecer.
     */
    suspend fun addAndProject(add: JsonObject, project: Boolean = true, preview: Boolean = false) {
        val items = _state.value?.service?.items.orEmpty()
        val before = items.map { it.id }.toSet()
        val reused = reusedItem(add, items)
        send(add)
        if (!project) return
        val id = reused?.id ?: withTimeout(4000) {
            state.first { s -> s != null && s.service.items.any { it.id !in before } }!!
                .service.items.last { it.id !in before }.id
        }
        send(cmd(if (preview) "preview" else "go_live", "item" to id, "slide" to 0))
    }

    /** Fila de envio de fotos, vídeos e músicas deste celular. */
    val uploads = Uploads(this)

    /** Para a câmera e o envio de arquivos (mesmas regras de rede). */
    val httpClient: OkHttpClient get() = http

    /** Endereço para transmitir a câmera deste celular. */
    fun cameraUrl(id: String, name: String, cable: Boolean = false): String {
        val to = if (cable) "127.0.0.1:$USB_PORT" else "${host.address}:${host.port}"
        return "ws://$to/camera/publish?token=${enc(token ?: "")}&id=${enc(id)}&name=${enc(name)}"
    }

    /** Endereço do telão em vídeo para a tela [id] deste celular. */
    fun screenUrl(id: String, cable: Boolean): String {
        val to = if (cable) "127.0.0.1:$USB_PORT" else "${host.address}:${host.port}"
        return "ws://$to/screen/video?token=${enc(token ?: "")}&id=${enc(id)}"
    }

    private val quick = http.newBuilder().callTimeout(600, TimeUnit.MILLISECONDS).build()

    /** O cabo USB leva a este mesmo computador? Ele faz a porta [USB_PORT] daqui cair lá. */
    fun cableThere(): Boolean = computer.id.isNotEmpty() && runCatching {
        quick.newCall(Request.Builder().url("http://127.0.0.1:$USB_PORT/info").build()).execute().use { r ->
            LumenJson.parseToJsonElement(r.body!!.string()).jsonObject["id"]?.jsonPrimitive?.content == computer.id
        }
    }.getOrDefault(false)

    /**
     * Manda um arquivo do celular para a biblioteca do Lumen. Vai aos pedaços
     * (vídeo grande não carrega todo na memória); `progress` recebe 0..1.
     */
    suspend fun upload(
        resolver: android.content.ContentResolver,
        uri: android.net.Uri,
        background: Boolean,
        /** Arquivo da galeria: já traz nome, tamanho e duração. */
        file: PhoneMedia? = null,
        progress: (Float) -> Unit,
    ): MediaItem = LumenJson.decodeFromString<MediaItem>(sendFile(resolver, uri, "&background=$background", file, progress))

    private suspend fun sendFile(
        resolver: android.content.ContentResolver,
        uri: android.net.Uri,
        extra: String,
        file: PhoneMedia?,
        progress: (Float) -> Unit,
    ): String = kotlinx.coroutines.withContext(Dispatchers.IO) {
        var name = file?.name ?: "arquivo"
        var size = file?.size ?: -1L
        if (file == null) resolver.query(uri, null, null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                val n = c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                val sz = c.getColumnIndex(android.provider.OpenableColumns.SIZE)
                if (n >= 0) c.getString(n)?.let { name = it }
                if (sz >= 0 && !c.isNull(sz)) size = c.getLong(sz)
            }
        }
        // Sem extensão no nome (alguns apps de galeria): usa o tipo do arquivo.
        if (!name.contains('.')) {
            val ext = resolver.getType(uri)?.let { android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(it) }
            if (ext != null) name = "$name.$ext"
        }
        val body = fileBody(resolver, uri, size, progress)
        val url = "${host.base}/upload?token=${enc(token ?: "")}&name=${enc(name)}$extra" +
            (file?.let { "&duration_ms=${it.durationMs}&width=${it.width}&height=${it.height}" } ?: "")
        val client = http.newBuilder().writeTimeout(0, TimeUnit.SECONDS).readTimeout(60, TimeUnit.SECONDS).build()
        val res = try {
            client.newCall(Request.Builder().url(url).post(body).build()).execute()
        } catch (e: java.io.IOException) {
            throw LumenException("Envio interrompido: verifique o Wi-Fi")
        }
        res.use { r ->
            val text = r.body?.string().orEmpty()
            if (!r.isSuccessful) {
                val msg = runCatching { LumenJson.parseToJsonElement(text).jsonObject["error"]?.jsonPrimitive?.content }.getOrNull()
                throw LumenException(msg ?: "O Lumen recusou o arquivo (${r.code})")
            }
            text
        }
    }

    /**
     * Manda um PowerPoint ou PDF. O computador converte (leva alguns segundos) e guarda na
     * mídia; a resposta já é a apresentação pronta. `progress` recebe 0..1 do envio.
     */
    suspend fun uploadPresentation(
        resolver: android.content.ContentResolver,
        uri: android.net.Uri,
        name: String,
        size: Long,
        progress: (Float) -> Unit,
    ): Presentation = kotlinx.coroutines.withContext(Dispatchers.IO) {
        val url = "${host.base}/upload/presentation?token=${enc(token ?: "")}&name=${enc(name)}"
        // Converter um PowerPoint grande pode levar mais de um minuto.
        val client = http.newBuilder().writeTimeout(0, TimeUnit.SECONDS).readTimeout(5, TimeUnit.MINUTES).build()
        val res = try {
            client.newCall(Request.Builder().url(url).post(fileBody(resolver, uri, size, progress)).build()).execute()
        } catch (e: java.io.IOException) {
            throw LumenException("Envio interrompido: verifique o Wi-Fi")
        }
        res.use { r ->
            val text = r.body?.string().orEmpty()
            if (!r.isSuccessful) {
                val msg = runCatching { LumenJson.parseToJsonElement(text).jsonObject["error"]?.jsonPrimitive?.content }.getOrNull()
                throw LumenException(msg ?: "O Lumen recusou o arquivo (${r.code})")
            }
            LumenJson.decodeFromString<Presentation>(text)
        }
    }

    /** Corpo do envio lido aos pedaços (arquivo grande não carrega todo na memória). */
    private fun fileBody(resolver: android.content.ContentResolver, uri: android.net.Uri, size: Long, progress: (Float) -> Unit) =
        object : okhttp3.RequestBody() {
            override fun contentType() = "application/octet-stream".toMediaType()
            override fun contentLength() = size
            override fun writeTo(sink: okio.BufferedSink) {
                val input = resolver.openInputStream(uri) ?: throw LumenException("Não consegui abrir o arquivo")
                input.use {
                    val buf = ByteArray(256 * 1024)
                    var sent = 0L
                    while (true) {
                        val n = it.read(buf)
                        if (n < 0) break
                        sink.write(buf, 0, n)
                        sent += n
                        if (size > 0) progress((sent.toFloat() / size).coerceIn(0f, 1f))
                    }
                }
            }
        }
}

private fun enc(s: String): String = java.net.URLEncoder.encode(s, "UTF-8")

class LumenException(message: String) : Exception(message)

/** Comando do Lumen em JSON: `cmd("go_live", "item" to id, "slide" to 0)`. */
fun cmd(type: String, vararg args: Pair<String, Any?>): JsonObject = buildJsonObject {
    put("type", type)
    for ((k, v) in args) when (v) {
        null -> {}
        is String -> put(k, v)
        is Int -> put(k, v)
        is Long -> put(k, v)
        is Boolean -> put(k, v)
        is Double -> put(k, v)
        is JsonElement -> put(k, v)
        else -> put(k, v.toString())
    }
}
