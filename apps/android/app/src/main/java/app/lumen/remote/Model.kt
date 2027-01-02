package app.lumen.remote

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNamingStrategy
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

// Espelho do estado ao vivo do Lumen (crates/lumen-core/src/model.rs).
// Campos que o app não usa ficam de fora (o JSON ignora o que sobra).

@OptIn(ExperimentalSerializationApi::class)
val LumenJson = Json {
    ignoreUnknownKeys = true
    namingStrategy = JsonNamingStrategy.SnakeCase
    explicitNulls = false
    coerceInputValues = true
}

@Serializable
data class Slide(
    val label: String = "",
    val text: String = "",
    val footer: String? = null,
    val image: String? = null,
    /** "other" (sempre aparece), "reference" (versículo) ou "song_info" (nome e autor da música). */
    val footerKind: String = "other",
    /** Cifra do slide no tom do culto (vazia se a música não tem cifra). */
    val chords: List<ChordRow> = emptyList(),
) {
    /** Rodapé que aparece no telão com este estilo (igual a `Slide::visible_footer` do Rust). */
    fun visibleFooter(style: SlideStyle): String? {
        val show = when (footerKind) {
            "reference" -> style.showReference
            "song_info" -> style.showSongInfo
            else -> true
        }
        return footer?.takeIf { show && it.isNotBlank() }
    }
}

@Serializable
data class MediaRef(
    val id: Long = 0,
    val kind: String = "image",
    val file: String = "",
    val thumb: String? = null,
    val looped: Boolean = false,
    val durationMs: Long = 0,
    val name: String = "",
)

@Serializable
data class ServiceItem(
    val id: String,
    val kind: String,
    val title: String,
    val subtitle: String = "",
    val source: String? = null,
    val slides: List<Slide> = emptyList(),
    val media: MediaRef? = null,
    val song: SongMeta? = null,
    /** Entrou na hora (projetado direto), não com "Adicionar ao culto": selo "na hora". */
    val adhoc: Boolean = false,
)

/** Linha da cifra: acordes posicionados sobre a letra. */
@Serializable
data class ChordRow(val chords: String = "", val text: String = "")

/** Tom e andamento de uma música no culto (`playKey` vazio = tom original). */
@Serializable
data class SongMeta(val key: String = "", val playKey: String = "", val bpm: Int = 0, val ccli: String = "") {
    val currentKey: String get() = playKey.ifEmpty { key }
}

@Serializable
data class Service(val name: String = "", val items: List<ServiceItem> = emptyList())

@Serializable
data class Cursor(val item: String, val slide: Int)

@Serializable
data class Playback(
    val playing: Boolean = false,
    val positionMs: Long = 0,
    val atMs: Long = 0,
    val volume: Int = 100,
    val muted: Boolean = false,
) {
    fun position(now: Long): Long = if (playing) positionMs + maxOf(0, now - atMs) else positionMs
}

@Serializable
data class Timer(val running: Boolean = false, val elapsedMs: Long = 0, val atMs: Long = 0, val goalMs: Long = 0) {
    fun elapsed(now: Long): Long = elapsedMs + if (running) maxOf(0, now - atMs) else 0
}

@Serializable
data class StageMessage(val text: String, val atMs: Long = 0)

@Serializable
data class Stage(val message: StageMessage? = null, val preach: Timer = Timer())

@Serializable
data class LiveState(
    val revision: Long = 0,
    val service: Service = Service(),
    val preview: Cursor? = null,
    val live: Cursor? = null,
    val previewSlide: Slide? = null,
    val liveSlide: Slide? = null,
    val liveMedia: MediaRef? = null,
    val liveMediaItem: String? = null,
    val playback: Playback = Playback(),
    val liveAudio: MediaRef? = null,
    val liveAudioItem: String? = null,
    val audioPlayback: Playback = Playback(),
    /** Câmeras de celular transmitindo agora. */
    val cameras: List<Camera> = emptyList(),
    val liveCamera: String? = null,
    val mode: String = "normal",
    val stage: Stage = Stage(),
    val sceneSet: SceneSet = SceneSet(),
    val buses: List<Bus> = emptyList(),
    val interactive: Interactive = Interactive(),
    /** Última versão da Bíblia escolhida, no computador ou no celular ("ARC"; vazio = a primeira). */
    val bibleVersion: String = "",
    /** Camadas do telão de baixo para cima: a última fica por cima. */
    val stack: List<String> = listOf("media", "text", "interactive"),
) {
    /** A versão da Bíblia a usar: a escolhida por último, se está instalada; senão a primeira. */
    fun bibleVersionIn(versions: List<BibleVersion>): String? =
        versions.firstOrNull { it.abbrev.equals(bibleVersion, ignoreCase = true) }?.abbrev ?: versions.firstOrNull()?.abbrev

    fun scene(id: String?): SceneDef? = sceneSet.scenes.firstOrNull { it.id == id }

    /** Prévia/ar de uma saída (o computador cria na primeira troca). */
    fun bus(output: String): Bus = buses.firstOrNull { it.output == output }
        ?: Bus(output, sceneSet.scenes.firstOrNull()?.id ?: "", sceneSet.scenes.getOrNull(1)?.id ?: sceneSet.scenes.firstOrNull()?.id ?: "")
    fun item(id: String?): ServiceItem? = service.items.firstOrNull { it.id == id }

    /** A câmera aparece agora: no telão (sem cenas) ou numa cena no ar de alguma saída. */
    fun cameraOnAir(id: String): Boolean = liveCamera == id || sceneSet.on && buses.any { b ->
        scene(b.program)?.layers?.any { it.type == "camera" && it.visible && sceneSet.cameraOf(it) == id } == true
    }
}

@Serializable
data class Camera(val id: String, val name: String)

@Serializable
data class OutputConfig(val id: String, val name: String, val role: String = "presentation", val network: Boolean = false, val scenes: Boolean = false)

// ---- Cenas (iguais ao núcleo; campos com os mesmos padrões para ir e voltar sem perder nada) ----

@Serializable
data class SceneLayer(
    val id: String,
    val type: String,
    /** Vaga de câmera: só de computador até a 0.3.0. */
    val slot: Int = 0,
    /** A entrada que a câmera mostra (id da câmera). */
    val source: String? = null,
    val x: Float,
    val y: Float,
    val w: Float,
    val h: Float,
    val visible: Boolean = true,
    val fit: String = "fill",
    val radius: Int = 0,
    val border: String = "none",
    val shadow: String = "none",
    val mirror: Boolean = false,
    val enter: String = "none",
    val enterMs: Int = 400,
    /** Corte da fonte (feito no computador); o celular só preserva ao salvar. */
    val crop: SceneCrop = SceneCrop(),
    // Imagem (type "photo"): o ajuste é feito no computador; o celular mostra e preserva.
    /** Arquivo da foto, na mídia do computador. */
    val file: String? = null,
    /** Ampliação em %. */
    val zoom: Int = 100,
    /** Que parte aparece: 0 = esquerda/cima, 100 = direita/baixo. */
    val panX: Float = 50f,
    val panY: Float = 50f,
    /** Quartos de volta no sentido horário. */
    val turn: Int = 0,
    /** Quanto escurece, em %. */
    val dark: Int = 0,
)

/** Onde a foto [iw]×[ih] (já girada) fica numa caixa [bw]×[bh]: x, y, largura, altura (igual ao `photo_rect` do Rust). */
fun photoRect(bw: Float, bh: Float, iw: Float, ih: Float, l: SceneLayer): FloatArray {
    val kx = bw / iw.coerceAtLeast(1f)
    val ky = bh / ih.coerceAtLeast(1f)
    val k = (if (l.fit == "fit") minOf(kx, ky) else maxOf(kx, ky)) * l.zoom / 100f
    val w = iw.coerceAtLeast(1f) * k
    val h = ih.coerceAtLeast(1f) * k
    return floatArrayOf((bw - w) * l.panX / 100f, (bh - h) * l.panY / 100f, w, h)
}

/** Corte de cada lado, em % da fonte (igual ao `Crop` do Rust). */
@Serializable
data class SceneCrop(val left: Float = 0f, val top: Float = 0f, val right: Float = 0f, val bottom: Float = 0f)

@Serializable
data class SceneDef(
    val id: String,
    val name: String,
    val layers: List<SceneLayer> = emptyList(),
    val auto: List<JsonElement> = emptyList(),
    val template: String? = null,
    /** O que a cena faz com a música; o app só guarda, para não apagar ao ajustar a cena. */
    val sound: String = "keep",
)

@Serializable
data class SceneSet(
    /** "Usar cenas" (computador sem essa chave, até a 0.2.5: sempre ligado). */
    val on: Boolean = true,
    val scenes: List<SceneDef> = emptyList(),
    val slots: List<String?> = emptyList(),
    val speaker: String = "",
) {
    /** A entrada que a camada mostra (computador até a 0.3.0: pode vir da vaga). */
    fun cameraOf(l: SceneLayer): String? = l.source ?: slots.getOrNull(l.slot)
}

@Serializable
data class Interactive(
    val showing: String? = null,
    val countdown: Countdown? = null,
    val quiz: QuizState? = null,
    val raffle: Raffle? = null,
)

@Serializable
data class Countdown(val endsMs: Long, val title: String = "")

@Serializable
data class QuizQuestion(val text: String, val options: List<String> = emptyList(), val correct: Int = 0)

@Serializable
data class QuizDef(val title: String, val questions: List<QuizQuestion> = emptyList(), val seconds: Int = 40)

@Serializable
data class QuizState(val def: QuizDef, val index: Int = 0, val reveal: Boolean = false, val ranking: Boolean = false, val names: Map<String, String> = emptyMap())

@Serializable
data class Raffle(val pool: List<String> = emptyList(), val picked: List<String> = emptyList())

@Serializable
data class Bus(val output: String, val program: String, val preview: String, val transitionMs: Int = 500)

@Serializable
data class GeneralSettings(val churchName: String = "", val computerName: String = "", val text: SlideStyle = SlideStyle())

/** Nome da função do aparelho (definida no computador, Configurações › Controle remoto). */
fun roleLabel(role: String?): String? = when (role) {
    "admin" -> "Administrador"
    "operator" -> "Operador"
    "musician" -> "Músico"
    "preacher" -> "Pregador"
    "display" -> "Só tela"
    "camera" -> "Só câmera"
    else -> null
}

/**
 * O que a função do aparelho libera no app: cada um vê só o que pode usar. É só a aparência; quem
 * manda é o computador, que confere cada comando (`Role::allows` no Rust).
 */
enum class Access {
    /** Administrador e operador (e computador antigo, que não diz a função): tudo. */
    Full,
    /** Letra e cifra no ar, Anterior/Próximo e as músicas do culto. */
    Musician,
    /** Cronômetro, Bíblia só para ler e o retorno. */
    Preacher,
    /** Só tela: abre direto como tela. */
    Screen,
    /** Só câmera: abre direto na câmera. */
    Camera,
}

fun accessOf(role: String?): Access = when (role) {
    "musician" -> Access.Musician
    "preacher" -> Access.Preacher
    "display" -> Access.Screen
    "camera" -> Access.Camera
    else -> Access.Full
}

/** Em que o celular está sendo usado. Escolhido em Mais, fica guardado até a pessoa sair pela tela. */
enum class Mode { Control, Camera, Screen }

/** O modo de agora: a função manda; onde ela deixa escolher, vale o escolhido. */
fun modeFor(access: Access, chosen: Mode): Mode = when (access) {
    Access.Camera -> Mode.Camera
    Access.Screen -> Mode.Screen
    Access.Musician -> Mode.Control
    Access.Preacher -> if (chosen == Mode.Screen) Mode.Screen else Mode.Control
    Access.Full -> chosen
}

/**
 * O modo escolhido continua valendo com esta função? Senão o app o esquece: se o computador
 * devolver a função de antes, o celular volta para o controle, não para a câmera.
 */
fun keepsMode(access: Access, chosen: Mode): Boolean =
    chosen == Mode.Control || ((access == Access.Full || access == Access.Preacher) && modeFor(access, chosen) == chosen)

/** Parte do estilo do texto (Configurações › Texto e slides) que o app usa. Padrões iguais aos do Rust. */
@Serializable
data class SlideStyle(val showReference: Boolean = true, val showSongInfo: Boolean = false)

/** Apresentação (PowerPoint/PDF) guardada na mídia do computador. */
@Serializable
data class Presentation(
    val id: Long,
    val title: String = "",
    val slides: List<Slide> = emptyList(),
    val sizeBytes: Long = 0,
    val fromPhone: Boolean = false,
    val addedAt: Long = 0,
)

@Serializable
data class SongSummary(val id: Long, val title: String, val artist: String = "", val key: String = "")

@Serializable
data class BibleVersion(val abbrev: String, val name: String)

@Serializable
data class Verse(val verse: Int, val text: String)

@Serializable
data class BibleLookup(
    val display: String,
    val bookName: String,
    val chapter: Int,
    val chapters: Int = 0,
    val verseStart: Int? = null,
    val verseEnd: Int? = null,
    val verses: List<Verse> = emptyList(),
)

@Serializable
data class MediaItem(
    val id: Long,
    val kind: String,
    val name: String,
    val file: String,
    val thumb: String? = null,
    val durationMs: Long = 0,
    val sizeBytes: Long = 0,
    val background: Boolean = false,
)

/**
 * Um computador com o Lumen na rede. O [id] é a identificação fixa dele: o IP muda de uma rede para
 * outra, ela não. Vazio = ainda não se sabe (endereço digitado) ou Lumen antigo, que não a manda.
 */
data class Host(val name: String, val address: String, val port: Int, val id: String = "") {
    val base get() = "http://$address:$port"
}

/** É o mesmo computador, talvez em outro IP? Pela identificação; se um dos dois não a tem, pelo nome. */
fun sameComputer(a: Host, b: Host): Boolean =
    if (a.id.isNotEmpty() && b.id.isNotEmpty()) a.id == b.id else a.name == b.name

/** Quem respondeu em [h], pela mensagem `hello` do Lumen (o antigo não manda a identificação). */
fun JsonObject.computerAt(h: Host): Host = h.copy(
    name = this["name"]?.jsonPrimitive?.contentOrNull?.ifBlank { null } ?: h.name,
    id = this["id"]?.jsonPrimitive?.contentOrNull ?: "",
)

/** Onde a autorização de um computador fica guardada, da chave mais certa para a menos. */
fun tokenKeys(h: Host): List<String> = listOfNotNull(
    h.id.takeIf { it.isNotEmpty() }?.let { "token#id:$it" },
    "token:${h.address}:${h.port}",
    h.name.takeIf { it != h.address }?.let { "token#name:$it" },
)

/**
 * O item do culto que o computador reaproveita num `add_song`/`add_media` (igual ao núcleo,
 * `apply_to_state`): projetado na hora (`adhoc`), qualquer um igual que já está no culto; adicionado
 * de propósito, só um igual que tinha entrado na hora (ele passa a ficar). Nulo = entra um novo.
 */
fun reusedItem(add: JsonObject, items: List<ServiceItem>): ServiceItem? {
    val (field, kinds) = when (add["type"]?.jsonPrimitive?.contentOrNull) {
        "add_song" -> "song_id" to setOf("song")
        "add_media" -> "media_id" to setOf("video", "image", "audio")
        else -> return null
    }
    val source = add[field]?.jsonPrimitive?.contentOrNull ?: return null
    val adhoc = add["adhoc"]?.jsonPrimitive?.booleanOrNull == true
    return items.firstOrNull { it.kind in kinds && it.source == source && (adhoc || it.adhoc) }
}
