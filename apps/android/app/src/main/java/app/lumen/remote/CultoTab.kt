package app.lumen.remote

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Aba "Culto" (prancha 11c): busca no topo e a ordem do culto. */
@Composable
fun ServiceTab(client: LumenClient, s: LiveState) {
    var query by rememberSaveable { mutableStateOf("") }
    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Ordem do culto")
        SearchBox(query, { query = it }, "Buscar música, versículo, mídia…", Modifier.padding(horizontal = 16.dp))
        if (query.isNotBlank()) SearchResults(client, query) { query = "" } else ServiceList(client, s)
    }
}

/** Aba "Músicas" do músico: as do culto. Tocar abre os slides; tocar num slide o põe no telão. */
@Composable
fun SongsTab(client: LumenClient, s: LiveState) {
    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Músicas do culto")
        ServiceList(client, s, songsOnly = true)
    }
}

/** Campo de busca do design: fundo escuro, lupa, sem borda. */
@Composable
fun SearchBox(value: String, onChange: (String) -> Unit, hint: String, modifier: Modifier = Modifier, trailing: @Composable () -> Unit = {}) {
    Row(
        modifier.fillMaxWidth().height(46.dp).clip(RoundedCornerShape(14.dp)).background(C.s1).padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Icon(Icons.Filled.Search, null, tint = C.mu)
        Box(Modifier.weight(1f)) {
            if (value.isEmpty()) Text(hint, color = C.dim, fontSize = 16.sp, maxLines = 1)
            BasicTextField(
                value = value, onValueChange = onChange, singleLine = true,
                textStyle = TextStyle(color = C.tx, fontSize = 16.sp), cursorBrush = SolidColor(C.prL),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (value.isNotEmpty()) {
            Icon(Icons.Filled.Close, "Limpar", tint = C.mu, modifier = Modifier.size(20.dp).clickable { onChange("") })
        }
        trailing()
    }
}

@Composable
private fun ServiceList(client: LumenClient, s: LiveState, songsOnly: Boolean = false) {
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    val list = if (songsOnly) s.service.items.filter { it.kind == "song" } else s.service.items
    if (list.isEmpty()) {
        Empty(if (songsOnly) "Nenhuma música no culto ainda. Quando o operador puser uma, ela aparece aqui." else "A ordem do culto está vazia. Busque acima uma música, um versículo (ex.: Sl 23) ou uma mídia para adicionar.")
        return
    }
    val liveId = s.live?.item ?: s.liveMediaItem ?: s.liveAudioItem
    val liveIdx = s.service.items.indexOfFirst { it.id == liveId }
    LazyColumn(contentPadding = PaddingValues(16.dp, 14.dp, 16.dp, 20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        items(list, key = { it.id }) { item ->
            val idx = s.service.items.indexOf(item)
            val isLive = item.id == liveId
            val done = liveIdx >= 0 && idx < liveIdx
            val (kindName, kindColor) = kindInfo(item.kind)
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(if (isLive) C.s2 else C.s1)
                    .then(if (isLive) Modifier.border(2.dp, C.live, RoundedCornerShape(16.dp)) else Modifier),
            ) {
                Row(
                    Modifier.fillMaxWidth().clickable { open = if (open == item.id) null else item.id }.padding(16.dp, 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.width(4.dp).height(36.dp).clip(RoundedCornerShape(2.dp)).background(kindColor))
                    Column(Modifier.weight(1f).padding(start = 14.dp)) {
                        Text(
                            item.title, fontWeight = FontWeight.Bold, fontSize = 17.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                            color = if (done) C.mu else C.tx,
                        )
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            // Projetado na hora: sai da lista quando o Lumen abrir num outro dia.
                            if (item.adhoc) Text(
                                "na hora", color = C.mu, fontSize = 11.sp, fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(end = 6.dp).border(1.dp, C.s3, RoundedCornerShape(50)).padding(horizontal = 6.dp),
                            )
                            Text(kindName, color = kindColor, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                    if (isLive) Text("agora", color = C.live, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                    else if (item.slides.size > 1) Text("${item.slides.size} slides", color = C.dim, fontSize = 13.sp)
                }
                if (open == item.id) {
                    if (item.media == null) {
                        item.slides.forEachIndexed { i, sl ->
                            val on = s.live?.item == item.id && s.live?.slide == i
                            Column(
                                Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 3.dp).clip(RoundedCornerShape(12.dp))
                                    .background(if (on) C.live.copy(alpha = 0.18f) else C.bg)
                                    .clickable { client.send(cmd("go_live", "item" to item.id, "slide" to i)) }
                                    .padding(12.dp),
                            ) {
                                Text("${i + 1} · ${sl.label}", color = if (on) C.live else C.dim, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                Text(sl.text, maxLines = 4, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                    Row(Modifier.fillMaxWidth().padding(8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (!songsOnly) TextButton(onClick = { client.send(cmd("remove_item", "item" to item.id)) }) {
                            Icon(Icons.Filled.Delete, null, Modifier.size(16.dp), tint = C.mu)
                            Text(" Remover", fontSize = 13.sp, color = C.mu)
                        }
                        Box(Modifier.weight(1f))
                        FlatButton(
                            if (item.kind == "audio") "Tocar" else "Projetar", primary = true, icon = Icons.Filled.PlayArrow,
                            modifier = Modifier.height(44.dp),
                        ) { client.send(cmd("go_live", "item" to item.id, "slide" to 0)) }
                    }
                }
            }
        }
    }
}

/**
 * Uma linha de resultado da busca. `add` = botão + (fica no culto); `play` = Projetar, na hora
 * (Bíblia: o capítulo inteiro, com o Próximo seguindo; música e mídia: entram com o selo "na hora").
 */
private data class Hit(val key: String, val title: String, val detail: String, val kind: String, val add: JsonObject, val play: JsonObject)

@Composable
private fun SearchResults(client: LumenClient, query: String, onDone: () -> Unit) {
    val scope = rememberCoroutineScope()
    var hits by remember { mutableStateOf<List<Hit>?>(null) }
    // Versão da Bíblia: a escolhida por último (no computador ou no celular).
    var versions by remember { mutableStateOf<List<BibleVersion>>(emptyList()) }
    val live by client.state.collectAsStateWithLifecycle()
    val version = (live ?: LiveState()).bibleVersionIn(versions)
    LaunchedEffect(Unit) {
        runCatching { client.query<List<BibleVersion>>("bible_versions") }.onSuccess { versions = it }
    }
    LaunchedEffect(query, version) {
        delay(250)
        val out = ArrayList<Hit>()
        // Parece referência (tem número): tenta a Bíblia primeiro.
        val v = version
        if (v != null && query.any { it.isDigit() }) {
            runCatching {
                client.query<BibleLookup>("bible_lookup", buildJsonObject { put("reference", query); put("version", v) })
            }.onSuccess { r ->
                val a = r.verseStart
                val b = r.verseEnd ?: a
                val ref = "${r.bookName} ${r.chapter}" + (a?.let { ":" + if (b != null && b > it) "$it-$b" else "$it" } ?: "")
                val first = r.verses.firstOrNull { it.verse == (a ?: it.verse) }?.text.orEmpty()
                val at = "${r.bookName} ${r.chapter}" + (a?.let { ":$it" } ?: "")
                out += Hit("b:$ref", ref, "$v · $first", "bible", cmd("add_bible", "reference" to ref, "version" to v), cmd("show_bible", "reference" to at, "version" to v))
            }
        }
        runCatching { client.query<List<SongSummary>>("search_songs", buildJsonObject { put("query", query) }) }.onSuccess { list ->
            list.take(15).forEach { out += Hit("s:${it.id}", it.title, it.artist.ifBlank { "Música" }, "song", cmd("add_song", "song_id" to it.id), cmd("add_song", "song_id" to it.id, "adhoc" to true)) }
        }
        runCatching { client.query<List<MediaItem>>("list_media", buildJsonObject { put("filter", "all"); put("query", query) }) }.onSuccess { list ->
            list.take(10).forEach { out += Hit("m:${it.id}", it.name, kindInfo(it.kind).first, it.kind, cmd("add_media", "media_id" to it.id), cmd("add_media", "media_id" to it.id, "adhoc" to true)) }
        }
        hits = out
    }
    val list = hits
    when {
        list == null -> Empty("Buscando…")
        list.isEmpty() -> Empty("Nada encontrado. Para a Bíblia, use livro e capítulo (ex.: Jo 3:16, Sl 23).")
        else -> LazyColumn(contentPadding = PaddingValues(16.dp, 14.dp, 16.dp, 20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(list, key = { it.key }) { h ->
                val (kindName, kindColor) = kindInfo(h.kind)
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(C.s1).padding(start = 16.dp, top = 12.dp, bottom = 12.dp, end = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.width(4.dp).height(36.dp).clip(RoundedCornerShape(2.dp)).background(kindColor))
                    Column(Modifier.weight(1f).padding(start = 14.dp)) {
                        Text(h.title, fontWeight = FontWeight.Bold, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            if (h.kind == "bible") h.detail else "$kindName · ${h.detail}".removeSuffix(" · $kindName"),
                            color = if (h.kind == "bible") C.mu else kindColor, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                        )
                    }
                    IconButton(onClick = {
                        client.send(h.add)
                        client.reportError("${h.title} foi para o fim do culto")
                        onDone()
                    }) { Icon(Icons.Filled.Add, "Adicionar ao culto", tint = C.tx) }
                    Box(
                        Modifier.size(44.dp).clip(RoundedCornerShape(12.dp)).background(C.pr)
                            .clickable {
                                client.act(scope) {
                                    if (h.kind == "bible") send(h.play) else addAndProject(h.play)
                                    onDone()
                                }
                            },
                        contentAlignment = Alignment.Center,
                    ) { Icon(Icons.Filled.PlayArrow, "Projetar", tint = Color.White) }
                }
            }
        }
    }
}
