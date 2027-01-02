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
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Aba "Músicas" do músico: as do culto. Tocar abre os slides; tocar num slide o põe no telão. */
@Composable
fun SongsTab(client: LumenClient, s: LiveState) {
    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Músicas do culto")
        SongList(client, s)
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
private fun SongList(client: LumenClient, s: LiveState) {
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    val list = s.service.items.filter { it.kind == "song" }
    if (list.isEmpty()) {
        Empty("Nenhuma música no culto ainda. Quando o operador puser uma, ela aparece aqui.")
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
                        Box(Modifier.weight(1f))
                        FlatButton(
                            "Projetar", primary = true, icon = Icons.Filled.PlayArrow,
                            modifier = Modifier.height(44.dp),
                        ) { client.send(cmd("go_live", "item" to item.id, "slide" to 0)) }
                    }
                }
            }
        }
    }
}
