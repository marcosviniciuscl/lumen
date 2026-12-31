package app.lumen.remote

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Últimas referências projetadas (guardadas no celular). */
private object Recents {
    private fun prefs(c: Context) = c.getSharedPreferences("lumen", Context.MODE_PRIVATE)
    fun load(c: Context): List<String> = prefs(c).getString("bible_recent", "").orEmpty().split('|').filter { it.isNotBlank() }
    fun add(c: Context, ref: String): List<String> {
        val list = (listOf(ref) + load(c).filter { it != ref }).take(8)
        prefs(c).edit().putString("bible_recent", list.joinToString("|")).apply()
        return list
    }
}

/**
 * O que a aba Bíblia mostra. Fica acima da aba (em `ControlScreen`): trocar de aba e voltar
 * continua de onde estava (busca, capítulo, versículo escolhido e rolagem).
 */
class BibleUi {
    var versions by mutableStateOf<List<BibleVersion>>(emptyList())
    var version by mutableStateOf("")
    var ref by mutableStateOf("")
    var result by mutableStateOf<BibleLookup?>(null)
    var error by mutableStateOf<String?>(null)
    /** Versículo escolhido: Projetar começa nele e o Próximo segue para os seguintes. */
    var from by mutableStateOf<Int?>(null)
    /** Busca ("referência|versão") que deu o `result`: voltar à aba não busca de novo. */
    var loadedFor = ""
    /** Último versículo no ar que a aba acompanhou ("livro|capítulo|versículo|versão"). */
    var followed = ""
    val list = LazyListState()
}

/** Versículo da Bíblia no ar agora: livro, capítulo, versículo e versão. */
private data class BibleAir(val book: String, val chapter: Int, val verse: Int, val version: String) {
    val key get() = "$book|$chapter|$verse|$version"
}

/** O item no ar é da Bíblia? `source` "João 3|ARC" (ou "João 3:16-18|ARC") e rótulo "3:16". */
private fun bibleOnAir(s: LiveState): BibleAir? {
    val c = s.live ?: return null
    val it = s.item(c.item)?.takeIf { it.kind == "bible" } ?: return null
    val (refs, ver) = it.source?.split('|')?.takeIf { p -> p.size == 2 } ?: return null
    val (ch, v) = it.slides.getOrNull(c.slide)?.label?.split(':')?.mapNotNull { n -> n.toIntOrNull() }?.takeIf { n -> n.size == 2 } ?: return null
    return BibleAir(refs.substringBeforeLast(' '), ch, v, ver)
}

/** Aba "Bíblia" (prancha 11d). O pregador só lê: sem Projetar, e ela não pula do que ele está lendo. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun BibleTab(client: LumenClient, ui: BibleUi, access: Access) {
    val ctx = LocalContext.current
    var versions by ui::versions
    var version by ui::version
    var ref by ui::ref
    var result by ui::result
    var error by ui::error
    var from by ui::from
    var recents by remember { mutableStateOf(Recents.load(ctx)) }
    val live by client.state.collectAsStateWithLifecycle()
    val listState = ui.list

    LaunchedEffect(Unit) {
        runCatching { client.query<List<BibleVersion>>("bible_versions") }.onSuccess { versions = it }
    }
    // Versão: a escolhida por último em qualquer lugar (computador, Ctrl+K, outro celular), guardada
    // no computador (LiveState.bible_version). Escolheram lá: aqui acompanha.
    val chosen = live?.bibleVersion.orEmpty()
    // Quem só lê não muda nada no computador (o porteiro negaria com um erro).
    val canProject = access == Access.Full
    LaunchedEffect(chosen, versions) {
        val v = (live ?: LiveState()).bibleVersionIn(versions) ?: return@LaunchedEffect
        if (version.isBlank() || versions.any { it.abbrev.equals(chosen, ignoreCase = true) }) version = v
    }
    // Busca enquanto digita ("jo 3 16" → João 3:16). Voltando à aba, a busca já feita fica.
    LaunchedEffect(ref, version) {
        if (ref.isBlank() || version.isBlank()) { result = null; error = null; ui.loadedFor = ""; return@LaunchedEffect }
        val key = "$ref|$version"
        if (ui.loadedFor == key) return@LaunchedEffect
        delay(350)
        runCatching {
            client.query<BibleLookup>("bible_lookup", buildJsonObject { put("reference", ref); put("version", version) })
        }.onSuccess {
            result = it; error = null; ui.loadedFor = key
            from = it.verseStart ?: it.verses.firstOrNull()?.verse
            val i = it.verses.indexOfFirst { v -> v.verse == from }
            if (i >= 0) listState.scrollToItem(i)
        }.onFailure { error = it.message; result = null }
    }
    val selRef = result?.let { r -> from?.let { "${r.bookName} ${r.chapter}:$it" } }
    fun project(preview: Boolean) {
        val r = selRef?.takeIf { canProject } ?: return
        recents = Recents.add(ctx, r)
        // O computador põe o capítulo inteiro no culto: o Próximo (ou o volume) passa os versículos.
        client.send(cmd("show_bible", "reference" to r, "version" to version, "preview" to preview))
    }
    val air = live?.let(::bibleOnAir)
    // Versículo deste capítulo que está no ar agora.
    val liveVerse = air?.let { a ->
        val r = result ?: return@let null
        a.verse.takeIf { a.book == r.bookName && a.chapter == r.chapter && a.version.equals(version, ignoreCase = true) }
    }
    // Acompanha o que está no ar: ao abrir a aba (se mudou desde a última vez) e a cada Próximo,
    // também quando ele passa de capítulo. Sem Bíblia no ar, fica onde a pessoa parou.
    LaunchedEffect(air?.key) {
        val a = air ?: return@LaunchedEffect
        if (a.key == ui.followed) return@LaunchedEffect
        ui.followed = a.key
        val r = result
        if (r != null && r.bookName == a.book && r.chapter == a.chapter && version.equals(a.version, ignoreCase = true)) {
            from = a.verse
            val i = r.verses.indexOfFirst { v -> v.verse == a.verse }
            if (i >= 0) listState.animateScrollToItem(i)
        } else if (canProject || r == null) {
            version = a.version
            ref = "${a.book} ${a.chapter}:${a.verse}"
        }
    }

    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Bíblia")
        // Tira o versículo do telão; o app continua no mesmo capítulo.
        if (canProject) live?.let(::stopVerse)?.let { StopStrip(client, it, Modifier.padding(16.dp, 0.dp, 16.dp, 12.dp)) }
        // Busca com a referência entendida à direita.
        Row(
            Modifier.padding(horizontal = 16.dp).fillMaxWidth().height(50.dp).clip(RoundedCornerShape(14.dp)).background(C.s1)
                .border(2.dp, C.pr, RoundedCornerShape(14.dp)).padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(Icons.Filled.Search, null, tint = C.prL)
            Box(Modifier.weight(1f)) {
                if (ref.isEmpty()) Text("Ex.: jo 3 16, sl 23", color = C.dim, fontSize = 19.sp)
                BasicTextField(
                    value = ref, onValueChange = { ref = it }, singleLine = true,
                    textStyle = TextStyle(color = C.tx, fontSize = 19.sp, fontWeight = FontWeight.SemiBold), cursorBrush = SolidColor(C.prL),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { project(false) }),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            selRef?.let { Text(it, color = C.prL, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, maxLines = 1) }
        }
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(16.dp, 14.dp, 16.dp, 6.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            versions.forEach { v -> Pill(v.abbrev, on = v.abbrev == version, modifier = Modifier.width(64.dp)) {
                version = v.abbrev
                // Escolher aqui vale para todos (o computador guarda).
                if (canProject && !v.abbrev.equals(chosen, ignoreCase = true)) client.send(cmd("set_bible_version", "version" to v.abbrev))
            } }
        }

        val r = result
        LazyColumn(
            Modifier.weight(1f), state = listState,
            contentPadding = PaddingValues(16.dp, 8.dp, 16.dp, 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (r == null) {
                item {
                    Text(
                        error ?: if (canProject) "Digite livro, capítulo e versículo e toque em Projetar. Depois, Próximo (ou o volume) passa para o versículo seguinte."
                        else "Digite livro, capítulo e versículo para ler.",
                        color = if (error != null) C.live else C.mu, fontSize = 14.sp, modifier = Modifier.padding(vertical = 8.dp),
                    )
                }
            } else {
                items(r.verses, key = { it.verse }) { v ->
                    val sel = v.verse == from
                    val onAir = v.verse == liveVerse
                    val edge = if (onAir) C.live else C.pr
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(if (sel || onAir) C.s2 else C.s1)
                            .then(if (sel || onAir) Modifier.border(2.dp, edge, RoundedCornerShape(16.dp)) else Modifier)
                            .clickable { from = v.verse }
                            .padding(16.dp, 14.dp),
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Text(
                            "${v.verse}", color = if (onAir) C.live else if (sel) C.prL else C.dim,
                            fontWeight = FontWeight.Bold, fontSize = 14.sp, modifier = Modifier.padding(top = 2.dp),
                        )
                        Text(v.text, fontSize = 16.sp, lineHeight = 22.sp, modifier = Modifier.weight(1f))
                        if (onAir) Text("NO AR", color = C.live, fontSize = 11.sp, fontWeight = FontWeight.ExtraBold)
                    }
                }
            }
            if (recents.isNotEmpty()) {
                item {
                    Column(Modifier.padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        SectionLabel("Recentes")
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            recents.forEach { rr -> Pill(shortRef(rr), on = false) { ref = rr } }
                        }
                    }
                }
            }
        }
        if (r != null && canProject) {
            Row(Modifier.fillMaxWidth().padding(16.dp, 4.dp, 16.dp, 14.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                FlatButton("Prévia", Modifier.weight(1f), icon = Icons.Outlined.Visibility, enabled = selRef != null) { project(true) }
                FlatButton("Projetar", Modifier.weight(1f), primary = true, icon = Icons.Filled.PlayArrow, enabled = selRef != null) { project(false) }
            }
        }
    }
}

/** "Salmos 23:1" → "Sl 23:1" para caber na ficha. */
private fun shortRef(ref: String): String {
    val book = ref.substringBeforeLast(' ')
    val rest = ref.substringAfterLast(' ')
    val short = BOOK_ABBR[book] ?: book.take(3)
    return "$short $rest"
}

private val BOOK_ABBR = mapOf(
    "Gênesis" to "Gn", "Êxodo" to "Êx", "Levítico" to "Lv", "Números" to "Nm", "Deuteronômio" to "Dt", "Josué" to "Js",
    "Juízes" to "Jz", "Rute" to "Rt", "1 Samuel" to "1Sm", "2 Samuel" to "2Sm", "1 Reis" to "1Rs", "2 Reis" to "2Rs",
    "1 Crônicas" to "1Cr", "2 Crônicas" to "2Cr", "Esdras" to "Ed", "Neemias" to "Ne", "Ester" to "Et", "Jó" to "Jó",
    "Salmos" to "Sl", "Provérbios" to "Pv", "Eclesiastes" to "Ec", "Cânticos" to "Ct", "Isaías" to "Is", "Jeremias" to "Jr",
    "Lamentações" to "Lm", "Ezequiel" to "Ez", "Daniel" to "Dn", "Oseias" to "Os", "Joel" to "Jl", "Amós" to "Am",
    "Obadias" to "Ob", "Jonas" to "Jn", "Miqueias" to "Mq", "Naum" to "Na", "Habacuque" to "Hc", "Sofonias" to "Sf",
    "Ageu" to "Ag", "Zacarias" to "Zc", "Malaquias" to "Ml", "Mateus" to "Mt", "Marcos" to "Mc", "Lucas" to "Lc",
    "João" to "Jo", "Atos" to "At", "Romanos" to "Rm", "1 Coríntios" to "1Co", "2 Coríntios" to "2Co", "Gálatas" to "Gl",
    "Efésios" to "Ef", "Filipenses" to "Fp", "Colossenses" to "Cl", "1 Tessalonicenses" to "1Ts", "2 Tessalonicenses" to "2Ts",
    "1 Timóteo" to "1Tm", "2 Timóteo" to "2Tm", "Tito" to "Tt", "Filemom" to "Fm", "Hebreus" to "Hb", "Tiago" to "Tg",
    "1 Pedro" to "1Pe", "2 Pedro" to "2Pe", "1 João" to "1Jo", "2 João" to "2Jo", "3 João" to "3Jo", "Judas" to "Jd",
    "Apocalipse" to "Ap",
)
