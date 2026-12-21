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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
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

/** Aba "Bíblia" (prancha 11d). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun BibleTab(client: LumenClient) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var versions by remember { mutableStateOf<List<BibleVersion>>(emptyList()) }
    var version by rememberSaveable { mutableStateOf("") }
    var ref by rememberSaveable { mutableStateOf("") }
    var result by remember { mutableStateOf<BibleLookup?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var from by remember { mutableStateOf<Int?>(null) }
    var to by remember { mutableStateOf<Int?>(null) }
    var recents by remember { mutableStateOf(Recents.load(ctx)) }
    val listState = rememberLazyListState()

    LaunchedEffect(Unit) {
        runCatching { client.query<List<BibleVersion>>("bible_versions") }.onSuccess {
            versions = it
            if (version.isBlank()) version = it.firstOrNull()?.abbrev ?: ""
        }
    }
    // Busca enquanto digita ("jo 3 16" → João 3:16).
    LaunchedEffect(ref, version) {
        if (ref.isBlank() || version.isBlank()) { result = null; error = null; return@LaunchedEffect }
        delay(350)
        runCatching {
            client.query<BibleLookup>("bible_lookup", buildJsonObject { put("reference", ref); put("version", version) })
        }.onSuccess {
            result = it; error = null
            from = it.verseStart ?: it.verses.firstOrNull()?.verse
            to = it.verseEnd ?: it.verseStart ?: from
            val i = it.verses.indexOfFirst { v -> v.verse == from }
            if (i >= 0) listState.scrollToItem(i)
        }.onFailure { error = it.message; result = null }
    }
    val selRef = result?.let { r ->
        val a = from ?: return@let null
        val b = to ?: a
        "${r.bookName} ${r.chapter}:" + if (b > a) "$a-$b" else "$a"
    }
    fun project(preview: Boolean) {
        val r = selRef ?: return
        recents = Recents.add(ctx, r)
        client.act(scope) { addAndProject(cmd("add_bible", "reference" to r, "version" to version), preview = preview) }
    }

    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Bíblia")
        // Busca com a referência entendida à direita.
        Row(
            Modifier.padding(horizontal = 16.dp).fillMaxWidth().height(56.dp).clip(RoundedCornerShape(16.dp)).background(C.s1)
                .border(2.dp, C.pr, RoundedCornerShape(16.dp)).padding(horizontal = 16.dp),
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
            versions.forEach { v -> Pill(v.abbrev, on = v.abbrev == version, modifier = Modifier.width(64.dp)) { version = v.abbrev } }
        }

        val r = result
        LazyColumn(
            Modifier.weight(1f), state = listState,
            contentPadding = PaddingValues(16.dp, 8.dp, 16.dp, 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (r == null) {
                item {
                    Text(
                        error ?: "Digite livro, capítulo e versículo. Toque num versículo para escolher; toque em outro para fazer um trecho.",
                        color = if (error != null) C.live else C.mu, fontSize = 14.sp, modifier = Modifier.padding(vertical = 8.dp),
                    )
                }
            } else {
                items(r.verses, key = { it.verse }) { v ->
                    val a = from
                    val b = to ?: a
                    val sel = a != null && b != null && v.verse in minOf(a, b)..maxOf(a, b)
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(if (sel) C.s2 else C.s1)
                            .then(if (sel) Modifier.border(2.dp, C.pr, RoundedCornerShape(16.dp)) else Modifier)
                            .clickable {
                                // 1º toque escolhe; 2º faz o trecho; 3º recomeça.
                                if (from == null || from != to) { from = v.verse; to = v.verse }
                                else { val x = from!!; from = minOf(x, v.verse); to = maxOf(x, v.verse) }
                            }
                            .padding(16.dp, 14.dp),
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Text("${v.verse}", color = if (sel) C.prL else C.dim, fontWeight = FontWeight.Bold, fontSize = 14.sp, modifier = Modifier.padding(top = 2.dp))
                        Text(v.text, fontSize = 16.sp, lineHeight = 22.sp)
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
        if (r != null) {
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
