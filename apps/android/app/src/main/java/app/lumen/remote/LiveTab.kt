package app.lumen.remote

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronLeft
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** Aba "Ao vivo" (prancha 11b). O músico vê a cifra e só passa os slides de uma música. */
@Composable
fun LiveTab(client: LumenClient, s: LiveState, access: Access) {
    val general by client.general.collectAsStateWithLifecycle()
    val full = access == Access.Full
    val canPage = full || s.item(s.live?.item)?.kind == "song"
    // Botões de volume passam os slides enquanto esta aba está aberta.
    val current by rememberUpdatedState(client)
    DisposableEffect(canPage) {
        if (canPage) VolumeKeys.handler = { up -> current.send(cmd(if (up) "next" else "prev")) }
        onDispose { VolumeKeys.handler = null }
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenTitle(s.service.name.ifBlank { "Culto" }) { LatencyPill(client) }
        Column(Modifier.padding(16.dp, 0.dp, 16.dp, 20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            val liveItem = s.item(s.live?.item) ?: s.item(s.liveMediaItem)
            val slideNo = s.live?.slide ?: 0
            val liveLine = when {
                liveItem != null && s.live != null -> {
                    val sl = liveItem.slides.getOrNull(slideNo)
                    listOfNotNull("AO VIVO", liveItem.title, sl?.label?.let { "$it ${slideNo + 1}/${liveItem.slides.size}" }).joinToString(" · ")
                }
                liveItem != null -> "AO VIVO · ${liveItem.title}"
                s.liveMedia != null -> "AO VIVO · ${s.liveMedia.name.ifBlank { "Mídia" }}"
                else -> "NADA NO AR"
            }
            Text(
                liveLine, color = if (liveLine == "NADA NO AR") C.dim else C.live, fontWeight = FontWeight.ExtraBold, fontSize = 13.sp,
                letterSpacing = 0.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            if (full) stopTop(s)?.let { StopStrip(client, it) }
            StagePreview(client.host, s, general.text)

            // Músico (Configurações › Controle remoto): a cifra do que está no ar.
            val chords = s.liveSlide?.chords.orEmpty()
            if (access == Access.Musician && chords.isNotEmpty()) ChordCard(chords, liveItem?.song)

            // Próximo slide.
            SectionLabel("Próximo", Modifier.padding(top = 6.dp), C.prL)
            val nextItem = s.item(s.preview?.item)
            val next = s.previewSlide
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(C.s1).padding(16.dp, 14.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    next?.text?.lines()?.filter { it.isNotBlank() }?.joinToString(" / ")?.ifBlank { null } ?: "—",
                    fontSize = 16.sp, fontWeight = FontWeight.Medium, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    color = if (next == null) C.dim else C.tx,
                )
                if (next != null && nextItem != null) {
                    val idx = (s.preview?.slide ?: 0) + 1
                    Text(
                        (if (nextItem.id != liveItem?.id) "${nextItem.title} · " else "") + "${next.label} · $idx/${nextItem.slides.size}",
                        color = C.mu, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            // Partes do item no ar (V1, PC, C…): toque vai direto.
            if (canPage && liveItem != null && liveItem.media == null && liveItem.slides.size > 1) {
                val slides = liveItem.slides
                val pills: @Composable (Modifier) -> Unit = { m ->
                    slides.forEachIndexed { i, sl ->
                        Pill(shortLabel(sl.label, i), on = s.live?.item == liveItem.id && slideNo == i, modifier = m, onColor = C.live) {
                            client.send(cmd("go_live", "item" to liveItem.id, "slide" to i))
                        }
                    }
                }
                if (slides.size <= 6) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { pills(Modifier.weight(1f)) }
                } else {
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        pills(Modifier.widthIn(min = 52.dp))
                    }
                }
            }

            // Anterior / Próximo: os botões mais usados, os maiores da tela (sem
            // ocupar meia tela: o usuário achou os de 170 dp grandes demais).
            Row(Modifier.alpha(if (canPage) 1f else 0.4f), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Column(
                    Modifier.weight(1f).height(116.dp).clip(RoundedCornerShape(20.dp)).background(C.s2).clickable(canPage) { client.send(cmd("prev")) },
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                ) {
                    Icon(Icons.Filled.ChevronLeft, null, tint = C.tx, modifier = Modifier.size(30.dp))
                    Text("Anterior", color = C.mu, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 4.dp))
                }
                Column(
                    Modifier.weight(1.85f).height(116.dp).clip(RoundedCornerShape(20.dp)).background(C.pr).clickable(canPage) { client.send(cmd("next")) },
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                ) {
                    Icon(Icons.Filled.ChevronRight, null, tint = Color.White, modifier = Modifier.size(30.dp))
                    Text("Próximo", color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold, modifier = Modifier.padding(top = 4.dp))
                    Text("ou botão de volume ▲", color = Color.White.copy(alpha = 0.7f), fontSize = 12.sp)
                }
            }

            if (!canPage) Text("Anterior e Próximo funcionam com uma música no telão.", color = C.mu, fontSize = 13.sp)

            if (full) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf("clear" to "Limpar", "background" to "Fundo", "logo" to "Logo", "black" to "Preto").forEach { (mode, label) ->
                    val on = s.mode == mode
                    Box(
                        Modifier.weight(1f).height(40.dp).clip(RoundedCornerShape(12.dp)).background(if (on) C.live else C.s1)
                            .clickable { client.send(cmd("toggle_mode", "mode" to mode)) },
                        contentAlignment = Alignment.Center,
                    ) { Text(label, color = if (on) Color.White else C.tx, fontWeight = FontWeight.SemiBold, fontSize = 14.sp) }
                }
            }

            // Vídeo ou música tocando: o mesmo controle de "Tocando agora".
            if (full && (s.liveMedia?.kind == "video" || s.liveAudio != null)) {
                Section(if (s.liveAudio != null && (s.liveMedia?.kind != "video" || s.playback.muted)) "Música" else "Vídeo no telão") {
                    MediaControls(client, s, showTitle = true)
                }
            }
        }
    }
}

@Composable
fun Section(title: String, content: @Composable () -> Unit) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(C.s1).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        SectionLabel(title)
        content()
    }
}

/** Cifra do slide no ar, em fonte de largura fixa para os acordes ficarem sobre a letra. */
@Composable
private fun ChordCard(rows: List<ChordRow>, song: SongMeta?) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(C.s1).padding(16.dp, 14.dp)) {
        val head = listOfNotNull("CIFRA", song?.currentKey?.ifEmpty { null }?.let { "TOM $it" }, song?.bpm?.takeIf { it > 0 }?.let { "$it BPM" })
        Text(head.joinToString(" · "), color = C.warn, fontSize = 12.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = 0.5.sp)
        Column(Modifier.horizontalScroll(rememberScrollState()).padding(top = 8.dp)) {
            rows.forEach { r ->
                if (r.chords.isNotEmpty()) {
                    Text(r.chords, color = C.warn, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, fontSize = 15.sp, softWrap = false)
                }
                if (r.text.isNotEmpty()) Text(r.text, color = C.tx, fontFamily = FontFamily.Monospace, fontSize = 15.sp, softWrap = false)
            }
        }
    }
}
