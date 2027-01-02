package app.lumen.remote

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.concurrent.atomic.AtomicLong

/**
 * Fila de envio do celular para o computador. Um arquivo por vez; continua
 * mesmo saindo da tela de mídia. O que o computador já tem (mesmo nome e
 * tamanho) não é enviado de novo: abre na hora.
 */
class Uploads(private val client: LumenClient) {
    enum class Status { Waiting, Sending, Done, Failed }

    /** O que fazer quando o arquivo chegar ao computador. */
    enum class Then {
        /** Põe no telão na hora (vídeo com som). */
        Project,
        /** Põe no fim da ordem do culto. */
        AddToService,
        /** Põe no culto e projeta (o primeiro de vários selecionados). */
        AddAndProject,
        /** Só guarda no computador: "Só enviar", ou outro arquivo foi projetado depois. */
        Keep,
    }

    data class Job(
        val id: Long,
        val file: PhoneMedia,
        val then: Then,
        val status: Status = Status.Waiting,
        val progress: Float = 0f,
        val media: MediaItem? = null,
        val error: String? = null,
        /** Foto ou música só para projetar: não fica guardada no computador. */
        val temporary: Boolean = false,
    )

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val queue = Channel<Pair<Long, ContentResolver>>(Channel.UNLIMITED)
    private val ids = AtomicLong(1)

    private val _jobs = MutableStateFlow<List<Job>>(emptyList())
    val jobs: StateFlow<List<Job>> = _jobs.asStateFlow()

    /** Arquivos do celular que o computador já tem (chave: [PhoneMedia.key]). */
    private val _known = MutableStateFlow<Map<String, MediaItem>>(emptyMap())
    val known: StateFlow<Map<String, MediaItem>> = _known.asStateFlow()

    init {
        scope.launch {
            for ((id, resolver) in queue) run(id, resolver)
        }
    }

    /** Pergunta ao computador quais destes ele já tem. */
    suspend fun refreshKnown(files: List<PhoneMedia>) {
        if (files.isEmpty()) return
        val params = buildJsonObject {
            put("files", buildJsonArray {
                files.forEach { f -> add(buildJsonObject { put("name", f.name); put("size", f.size) }) }
            })
        }
        val found = runCatching { client.query<List<MediaItem?>>("known_media", params) }.getOrNull() ?: return
        _known.update { cur ->
            val next = cur.toMutableMap()
            files.forEachIndexed { i, f ->
                val m = found.getOrNull(i)
                if (m != null) next[f.key] = m else next.remove(f.key)
            }
            next
        }
    }

    /**
     * Manda (ou reaproveita) e depois faz `then`. Arquivos que já estão no
     * computador são usados na hora.
     */
    /**
     * "Projetar" um arquivo só: o que já está no computador abre de lá; senão vem direto do
     * celular, sem ficar guardado (o vídeo é lido por Wi-Fi; foto e música vão numa cópia).
     */
    fun project(ctx: Context, file: PhoneMedia) {
        scope.launch {
            if (_known.value[file.key] == null) refreshKnown(listOf(file))
            val resolver = ctx.contentResolver
            when {
                _known.value[file.key] != null -> add(resolver, listOf(file), Then.Project)
                file.kind == "video" -> {
                    keepPending()
                    // Não deu para ler daqui (Lumen antigo, arquivo de nuvem): copia, como antes.
                    PhoneVideo.project(ctx, client, file) { add(resolver, listOf(file), Then.Project) }
                }
                else -> {
                    keepPending()
                    val job = Job(ids.getAndIncrement(), file, Then.Project, temporary = true)
                    _jobs.update { it + job }
                    queue.trySend(job.id to resolver)
                }
            }
        }
    }

    /**
     * O último pedido manda: um arquivo grande que ainda está indo não entra por cima do que a
     * pessoa escolheu depois.
     */
    private fun keepPending() = _jobs.update { list ->
        list.map { if (it.status != Status.Done && it.then != Then.AddToService) it.copy(then = Then.Keep) else it }
    }

    fun add(resolver: ContentResolver, files: List<PhoneMedia>, then: Then) {
        if (then == Then.Project || then == Then.AddAndProject) keepPending()
        files.forEachIndexed { i, f ->
            // Vários selecionados para projetar: o primeiro vai ao ar, os outros
            // ficam na ordem do culto (o "Próximo" passa por eles).
            val action = if (then == Then.AddAndProject && i > 0) Then.AddToService else then
            val known = _known.value[f.key]
            val job = Job(ids.getAndIncrement(), f, action)
            if (known != null) {
                _jobs.update { it + job.copy(status = Status.Done, progress = 1f, media = known) }
                scope.launch { finish(job.copy(media = known)) }
            } else {
                _jobs.update { it + job }
                queue.trySend(job.id to resolver)
            }
        }
    }

    /** Envio de PowerPoint/PDF: o computador converte, guarda na mídia e projeta. */
    data class PresJob(
        val name: String,
        val progress: Float = 0f,
        /** Já chegou; o computador está convertendo. */
        val converting: Boolean = false,
        val done: Presentation? = null,
        val error: String? = null,
    )

    private val _presentation = MutableStateFlow<PresJob?>(null)
    val presentation: StateFlow<PresJob?> = _presentation.asStateFlow()

    fun sendPresentation(resolver: ContentResolver, uri: Uri, name: String, size: Long) {
        _presentation.value = PresJob(name)
        scope.launch {
            try {
                val p = client.uploadPresentation(resolver, uri, name, size) { prog ->
                    _presentation.update { it?.copy(progress = prog, converting = prog >= 1f) }
                }
                _presentation.value = PresJob(name, 1f, done = p)
                client.send(cmd("show_presentation", "id" to p.id))
            } catch (e: Exception) {
                _presentation.value = PresJob(name, error = e.message ?: "não consegui enviar")
            }
        }
    }

    fun clearPresentation() {
        _presentation.value = null
    }

    fun close() = scope.cancel()

    /** Tira da lista os que já terminaram. */
    fun clearDone() = _jobs.update { list -> list.filter { it.status == Status.Waiting || it.status == Status.Sending } }

    /** Tenta de novo um envio que falhou. */
    fun retry(resolver: ContentResolver, id: Long) {
        val job = _jobs.value.firstOrNull { it.id == id && it.status == Status.Failed } ?: return
        set(id) { it.copy(status = Status.Waiting, progress = 0f, error = null) }
        queue.trySend(job.id to resolver)
    }

    /** Arquivo do celular que virou esta mídia (para mostrar a miniatura local). */
    fun phoneFileOf(mediaId: Long): PhoneMedia? =
        _jobs.value.lastOrNull { it.media?.id == mediaId }?.file
            ?: _known.value.entries.firstOrNull { it.value.id == mediaId }?.let { e -> _jobs.value.firstOrNull { it.file.key == e.key }?.file }

    private fun set(id: Long, f: (Job) -> Job) = _jobs.update { list -> list.map { if (it.id == id) f(it) else it } }

    private suspend fun run(id: Long, resolver: ContentResolver) {
        val job = _jobs.value.firstOrNull { it.id == id } ?: return
        set(id) { it.copy(status = Status.Sending, progress = 0f) }
        try {
            var last = 0f
            val progress = { p: Float ->
                // Não atualiza a tela a cada pedacinho.
                if (p - last >= 0.01f || p >= 1f) {
                    last = p
                    set(id) { it.copy(progress = p) }
                }
            }
            val m = if (job.temporary) {
                val (temp, saved) = client.uploadTemporary(resolver, job.file, progress)
                if (temp != null) {
                    set(id) { it.copy(status = Status.Done, progress = 1f) }
                    // Pediram outra coisa enquanto ia: não entra no telão.
                    if (_jobs.value.first { it.id == id }.then == Then.Project) showTemporary(job.file, temp)
                    return
                }
                saved!!
            } else {
                client.upload(resolver, job.file.uri, false, job.file, progress)
            }
            _known.update { it + (job.file.key to m) }
            set(id) { it.copy(status = Status.Done, progress = 1f, media = m) }
            finish(_jobs.value.first { it.id == id })
        } catch (e: Exception) {
            set(id) { it.copy(status = Status.Failed, error = e.message ?: "Não consegui enviar") }
            client.reportError("${job.file.name}: ${e.message ?: "não consegui enviar"}")
        }
    }

    private fun showTemporary(file: PhoneMedia, temp: String) = client.send(
        cmd("show_remote", "kind" to file.kind, "source" to temp, "name" to file.name.substringBeforeLast('.').take(80), "duration_ms" to file.durationMs),
    )

    private suspend fun finish(job: Job) {
        val m = job.media ?: return
        when (job.then) {
            Then.Project -> client.send(cmd("set_media_layer", "media_id" to m.id, "sound" to true))
            Then.AddToService -> client.send(cmd("add_media", "media_id" to m.id))
            Then.Keep -> {}
            Then.AddAndProject -> runCatching { client.addAndProject(cmd("add_media", "media_id" to m.id, "adhoc" to true)) }
                .onFailure { client.reportError("Não consegui projetar: ${it.message}") }
        }
    }
}
