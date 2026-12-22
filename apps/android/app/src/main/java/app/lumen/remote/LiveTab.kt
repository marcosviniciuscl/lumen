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
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** Aba "Ao vivo" (prancha 11b). */
@Composable
fun LiveTab(client: LumenClient, s: LiveState) {
    val general by client.general.collectAsStateWithLifecycle()
    val role by client.role.collectAsStateWithLifecycle()
    // Botões de volume passam os slides enquanto esta aba está aberta.
    val current by rememberUpdatedState(client)
    DisposableEffect(Unit) {
        VolumeKeys.handler = { up -> current.send(cmd(if (up) "next" else "prev")) }
        onDispose { VolumeKeys.handler = null }
    }
    var alertOpen by remember { mutableStateOf(false) }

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
            StagePreview(client.host, s, general.text)

            // Músico (Configurações › Controle remoto): a cifra do que está no ar.
            val chords = s.liveSlide?.chords.orEmpty()
            if (role == "musician" && chords.isNotEmpty()) ChordCard(chords, liveItem?.song)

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
            if (liveItem != null && liveItem.media == null && liveItem.slides.size > 1) {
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
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Column(
                    Modifier.weight(1f).height(116.dp).clip(RoundedCornerShape(20.dp)).background(C.s2).clickable { client.send(cmd("prev")) },
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                ) {
                    Icon(Icons.Filled.ChevronLeft, null, tint = C.tx, modifier = Modifier.size(30.dp))
                    Text("Anterior", color = C.mu, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 4.dp))
                }
                Column(
                    Modifier.weight(1.85f).height(116.dp).clip(RoundedCornerShape(20.dp)).background(C.pr).clickable { client.send(cmd("next")) },
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                ) {
                    Icon(Icons.Filled.ChevronRight, null, tint = Color.White, modifier = Modifier.size(30.dp))
                    Text("Próximo", color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold, modifier = Modifier.padding(top = 4.dp))
                    Text("ou botão de volume ▲", color = Color.White.copy(alpha = 0.7f), fontSize = 12.sp)
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf("clear" to "Limpar", "background" to "Fundo", "logo" to "Logo", "black" to "Preto").forEach { (mode, label) ->
                    val on = s.mode == mode
                    Box(
                        Modifier.weight(1f).height(40.dp).clip(RoundedCornerShape(12.dp)).background(if (on) C.live else C.s1)
                            .clickable { client.send(cmd("toggle_mode", "mode" to mode)) },
                        contentAlignment = Alignment.Center,
                    ) { Text(label, color = if (on) Color.White else C.tx, fontWeight = FontWeight.SemiBold, fontSize = 14.sp) }
                }
            }

            // Aviso rápido na tela.
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(C.warn.copy(alpha = 0.13f))
                    .clickable { if (s.alert != null) client.send(cmd("hide_alert")) else alertOpen = true }.padding(16.dp, 11.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Icon(Icons.Outlined.Notifications, null, tint = C.warn)
                Text(
                    s.alert?.let { "Na tela: ${it.text}" } ?: "Enviar aviso rápido…",
                    color = C.warn, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, modifier = Modifier.weight(1f),
                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
                if (s.alert != null) Text("Tirar", color = C.warn, fontWeight = FontWeight.Bold)
            }

            // Vídeo ou música tocando: o mesmo controle de "Tocando agora".
            if (s.liveMedia?.kind == "video" || s.liveAudio != null) {
                Section(if (s.liveAudio != null && (s.liveMedia?.kind != "video" || s.playback.muted)) "Música" else "Vídeo no telão") {
                    MediaControls(client, s, showTitle = true)
                }
            }
        }
    }

    if (alertOpen) {
        var text by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { alertOpen = false },
            title = { Text("Aviso rápido") },
            text = {
                OutlinedTextField(
                    value = text, onValueChange = { text = it }, singleLine = true,
                    placeholder = { Text("Ex.: Mãe do Pedro, ao berçário") },
                )
            },
            confirmButton = {
                TextButton(enabled = text.isNotBlank(), onClick = {
                    client.send(cmd("show_alert", "text" to text.trim()))
                    alertOpen = false
                }) { Text("Exibir no telão") }
            },
            dismissButton = { TextButton(onClick = { alertOpen = false }) { Text("Cancelar") } },
        )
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
