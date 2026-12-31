package app.lumen.remote

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.serialization.json.JsonObject

/** O que o botão Parar tira do ar: nome para mostrar e o comando. */
class Stop(val name: String, val command: JsonObject)

fun stopVerse(s: LiveState): Stop? {
    val item = s.item(s.live?.item)?.takeIf { it.kind == "bible" } ?: return null
    return Stop(airName(s, item), cmd("clear_text"))
}

/** Aba Mídia: foto, vídeo ou música. Fundo em repetição com música: para a música. */
fun stopMedia(s: LiveState): Stop? {
    val visual = s.liveMedia
    val music = s.liveAudio
    fun name(m: MediaRef, id: String?, other: String) = m.name.ifBlank { s.item(id)?.title ?: other }
    return when {
        visual != null && !(visual.looped && music != null) -> Stop(name(visual, s.liveMediaItem, "mídia"), cmd("clear_media"))
        music != null -> Stop(name(music, s.liveAudioItem, "música"), cmd("stop_audio"))
        else -> null
    }
}

/** Ao vivo: o que está por cima no telão; sem nada nele, a música que toca. O de baixo volta. */
fun stopTop(s: LiveState): Stop? {
    for (layer in s.stack.asReversed()) {
        when (layer) {
            "interactive" -> s.interactive.showing?.let {
                val name = when (it) { "countdown" -> "contagem"; "quiz" -> "quiz"; else -> "sorteio" }
                return Stop(name, cmd("interactive_show", "what" to null))
            }
            "text" -> s.item(s.live?.item)?.let { return Stop(airName(s, it), cmd("clear_text")) }
            "media" -> {
                s.liveCamera?.let { id -> return Stop(s.cameras.firstOrNull { it.id == id }?.name ?: "câmera", cmd("hide_camera")) }
                // O fundo em repetição só sai se for a única coisa no ar.
                s.liveMedia?.takeIf { !it.looped || (s.live == null && s.liveAudio == null) }?.let { return stopMedia(s) }
            }
        }
    }
    return stopMedia(s)
}

/** "João 3:16" num versículo; nos outros, o título. */
private fun airName(s: LiveState, item: ServiceItem): String {
    val label = item.slides.getOrNull(s.live?.slide ?: 0)?.label.orEmpty()
    if (item.kind != "bible" || label.isBlank()) return item.title
    return item.title.replace(Regex("\\s+\\d+(:.*)?$"), "") + " " + label
}

/** Faixa "● No telão: João 3:16 — Parar", no alto de Ao vivo, Bíblia e Mídia. */
@Composable
fun StopStrip(client: LumenClient, stop: Stop, modifier: Modifier = Modifier, onOpen: (() -> Unit)? = null) {
    Row(
        modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(C.live.copy(alpha = 0.12f))
            .then(if (onOpen != null) Modifier.clickable(onClick = onOpen) else Modifier).padding(14.dp, 6.dp, 6.dp, 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("● ", color = C.live)
        Text("No telão: ${stop.name}", maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f), fontSize = 14.sp)
        if (onOpen != null) Text("Controlar", color = C.prL, fontWeight = FontWeight.SemiBold, fontSize = 14.sp, modifier = Modifier.padding(horizontal = 10.dp))
        Row(
            Modifier.height(44.dp).clip(RoundedCornerShape(10.dp)).background(C.live).clickable { client.send(stop.command) }.padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Filled.Stop, null, tint = Color.White)
            Text("Parar", color = Color.White, fontWeight = FontWeight.Bold, fontSize = 15.sp, modifier = Modifier.padding(start = 4.dp))
        }
    }
}
