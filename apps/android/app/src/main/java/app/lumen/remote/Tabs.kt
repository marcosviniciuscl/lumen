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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.MenuBook
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.filled.Image
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.TextFields
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

fun kindIcon(kind: String) = when (kind) {
    "song" -> Icons.Filled.MusicNote
    "bible" -> Icons.AutoMirrored.Filled.MenuBook
    "video" -> Icons.Filled.Videocam
    "image" -> Icons.Filled.Image
    "audio" -> Icons.Filled.MusicNote
    else -> Icons.Filled.TextFields
}

/** Roda uma ação do app; erro vira aviso. */
fun LumenClient.act(scope: kotlinx.coroutines.CoroutineScope, block: suspend LumenClient.() -> Unit) {
    scope.launch {
        runCatching { block() }.onFailure { e -> reportError(e.message ?: "Erro") }
    }
}

// ---------- Ordem do culto ----------

@Composable
fun ServiceTab(client: LumenClient, s: LiveState) {
    var open by rememberSaveable { mutableStateOf(s.live?.item) }
    if (s.service.items.isEmpty()) {
        Empty("A ordem do culto está vazia. Adicione músicas, Bíblia ou mídia pelas outras abas.")
        return
    }
    LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(s.service.items, key = { it.id }) { item ->
            val isLive = s.live?.item == item.id || s.liveMediaItem == item.id || s.liveAudioItem == item.id
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(C.s1)
                    .border(if (isLive) 2.dp else 0.dp, if (isLive) C.live else Color.Transparent, RoundedCornerShape(14.dp)),
            ) {
                Row(
                    Modifier.fillMaxWidth().clickable { open = if (open == item.id) null else item.id }.padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Icon(kindIcon(item.kind), null, tint = if (isLive) C.live else C.prL)
                    Column(Modifier.weight(1f)) {
                        Text(item.title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        if (item.subtitle.isNotBlank()) Text(item.subtitle, color = C.mu, fontSize = 12.sp, maxLines = 1)
                    }
                    if (item.media != null) {
                        TextButton(onClick = { client.send(cmd("go_live", "item" to item.id, "slide" to 0)) }) {
                            Text(if (item.kind == "audio") "Tocar" else "Projetar")
                        }
                    } else Icon(if (open == item.id) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore, null, tint = C.mu)
                }
                if (open == item.id) {
                    if (item.media == null) {
                        item.slides.forEachIndexed { i, sl ->
                            val on = s.live?.item == item.id && s.live?.slide == i
                            Column(
                                Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 3.dp).clip(RoundedCornerShape(10.dp))
                                    .background(if (on) C.live.copy(alpha = 0.18f) else C.s2)
                                    .clickable { client.send(cmd("go_live", "item" to item.id, "slide" to i)) }
                                    .padding(12.dp),
                            ) {
                                Text("${i + 1} · ${sl.label}", color = if (on) C.live else C.dim, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                Text(sl.text, maxLines = 4, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                    Row(Modifier.fillMaxWidth().padding(6.dp), horizontalArrangement = Arrangement.End) {
                        TextButton(onClick = { client.send(cmd("remove_item", "item" to item.id)) }) {
                            Icon(Icons.Filled.Delete, null, Modifier.size(16.dp)); Text(" Remover do culto", fontSize = 12.sp)
                        }
                    }
                }
            }
        }
    }
}

// ---------- Músicas ----------

@Composable
fun SongsTab(client: LumenClient) {
    val scope = rememberCoroutineScope()
    var query by rememberSaveable { mutableStateOf("") }
    var songs by remember { mutableStateOf<List<SongSummary>>(emptyList()) }
    LaunchedEffect(query) {
        delay(250)
        runCatching { client.query<List<SongSummary>>("search_songs", buildJsonObject { put("query", query) }) }
            .onSuccess { songs = it }
    }
    Column(Modifier.fillMaxSize()) {
        SearchField(query, { query = it }, "Título, artista ou trecho da letra")
        if (songs.isEmpty()) Empty(if (query.isBlank()) "Nenhuma música cadastrada." else "Nada encontrado.")
        LazyColumn(contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(songs, key = { it.id }) { song ->
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(C.s1).padding(start = 14.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(song.title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(listOf(song.artist, song.key).filter { it.isNotBlank() }.joinToString(" · ").ifBlank { " " }, color = C.mu, fontSize = 12.sp)
                    }
                    TextButton(onClick = { client.send(cmd("add_song", "song_id" to song.id)) }) { Text("+ Culto") }
                    Button(onClick = { client.act(scope) { addAndProject(cmd("add_song", "song_id" to song.id)) } }) { Text("Projetar") }
                }
            }
        }
    }
}

// ---------- Bíblia ----------

@Composable
fun BibleTab(client: LumenClient) {
    val scope = rememberCoroutineScope()
    var versions by remember { mutableStateOf<List<BibleVersion>>(emptyList()) }
    var version by rememberSaveable { mutableStateOf("") }
    var ref by rememberSaveable { mutableStateOf("") }
    var result by remember { mutableStateOf<BibleLookup?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var from by remember { mutableStateOf<Int?>(null) }
    var to by remember { mutableStateOf<Int?>(null) }
    var pick by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        runCatching { client.query<List<BibleVersion>>("bible_versions") }.onSuccess {
            versions = it
            if (version.isBlank()) version = it.firstOrNull()?.abbrev ?: ""
        }
    }
    fun lookup() {
        if (ref.isBlank() || version.isBlank()) return
        client.act(scope) {
            runCatching {
                query<BibleLookup>("bible_lookup", buildJsonObject { put("reference", ref); put("version", version) })
            }.onSuccess {
                result = it; error = null
                from = it.verseStart ?: it.verses.firstOrNull()?.verse
                to = it.verseEnd ?: it.verseStart ?: from
            }.onFailure { error = it.message; result = null }
        }
    }
    val selRef = result?.let { r ->
        val a = from ?: return@let null
        val b = to ?: a
        "${r.bookName} ${r.chapter}:" + if (b > a) "$a-$b" else "$a"
    }

    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(16.dp, 12.dp, 16.dp, 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box {
                OutlinedButton(onClick = { pick = true }) { Text(version.ifBlank { "Versão" }); Icon(Icons.Filled.ArrowDropDown, null) }
                DropdownMenu(expanded = pick, onDismissRequest = { pick = false }) {
                    versions.forEach { v ->
                        DropdownMenuItem(text = { Text("${v.abbrev} · ${v.name}") }, onClick = { version = v.abbrev; pick = false; lookup() })
                    }
                }
            }
            OutlinedTextField(
                value = ref, onValueChange = { ref = it }, singleLine = true, modifier = Modifier.weight(1f),
                placeholder = { Text("Ex.: Jo 3:16") },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { lookup() }),
                trailingIcon = { IconButton(onClick = { lookup() }) { Icon(Icons.Filled.Search, "Buscar") } },
            )
        }
        error?.let { Text(it, color = C.live, modifier = Modifier.padding(horizontal = 16.dp)) }
        val r = result
        if (r == null) {
            if (error == null) Empty("Digite a referência: livro, capítulo e versículos (ex.: Sl 23, Rm 8:28-30).")
        } else {
            Text("Toque num versículo para escolher; toque em outro para fazer um intervalo.", color = C.dim, fontSize = 12.sp,
                modifier = Modifier.padding(horizontal = 16.dp))
            LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                items(r.verses, key = { it.verse }) { v ->
                    val a = from; val b = to ?: a
                    val sel = a != null && b != null && v.verse in minOf(a, b)..maxOf(a, b)
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp))
                            .background(if (sel) C.pr.copy(alpha = 0.16f) else Color.Transparent)
                            .clickable {
                                // 1º toque escolhe; 2º faz intervalo; 3º recomeça.
                                if (from == null || from != to) { from = v.verse; to = v.verse }
                                else { val x = from!!; from = minOf(x, v.verse); to = maxOf(x, v.verse) }
                            }
                            .padding(10.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text("${v.verse}", color = if (sel) C.prL else C.dim, fontWeight = FontWeight.Bold, fontSize = 12.sp, modifier = Modifier.padding(top = 2.dp))
                        Text(v.text, fontSize = 15.sp)
                    }
                }
            }
            Row(Modifier.fillMaxWidth().background(C.s1).padding(12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(selRef ?: "", fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                TextButton(enabled = selRef != null, onClick = {
                    client.send(cmd("add_bible", "reference" to selRef, "version" to version))
                }) { Text("+ Culto") }
                Button(enabled = selRef != null, onClick = {
                    client.act(scope) { addAndProject(cmd("add_bible", "reference" to selRef, "version" to version)) }
                }) { Text("Projetar") }
            }
        }
    }
}

// ---------- Mídia ----------

@Composable
fun SearchField(value: String, onChange: (String) -> Unit, hint: String) {
    OutlinedTextField(
        value = value, onValueChange = onChange, singleLine = true,
        modifier = Modifier.fillMaxWidth().padding(16.dp, 12.dp),
        leadingIcon = { Icon(Icons.Filled.Search, null) },
        placeholder = { Text(hint) },
    )
}

@Composable
fun Empty(text: String) {
    Text(text, color = C.mu, modifier = Modifier.fillMaxWidth().padding(32.dp), fontSize = 14.sp)
}
