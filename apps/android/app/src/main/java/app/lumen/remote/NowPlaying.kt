package app.lumen.remote

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.VolumeOff
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.CloudUpload
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay

/** O que o controle comanda: o vídeo/foto do telão ou a música. */
private class Target(val media: MediaRef, val audio: Boolean, val p: Playback, val title: String)

private fun target(s: LiveState): Target? {
    val visual = s.liveMedia
    val hasAudio = s.liveAudio != null
    val hasVideo = visual?.kind == "video"
    // Com os dois, controla o que tem som (fundo mudo + música → a música).
    val audio = hasAudio && (!hasVideo || s.playback.muted)
    val media = (if (audio) s.liveAudio else visual) ?: return null
    val item = s.item(if (audio) s.liveAudioItem else s.liveMediaItem)
    val title = item?.title ?: media.name.ifBlank {
        when (media.kind) { "video" -> "Vídeo"; "audio" -> "Música"; else -> "Foto" }
    }
    return Target(media, audio, if (audio) s.audioPlayback else s.playback, title)
}

/**
 * Controle do que está tocando (igual ao do computador): barra, ±10 s,
 * tocar/pausar, volume e parar. Usado na aba "Ao vivo" e em "Tocando agora".
 */
@Composable
fun MediaControls(client: LumenClient, s: LiveState, showTitle: Boolean = false) {
    val t = target(s) ?: return
    val media = t.media
    val p = t.p
    val dur = media.durationMs
    val timed = media.kind != "image"

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (showTitle) Text(t.title, fontWeight = FontWeight.SemiBold, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (timed) {
            var now by remember { mutableLongStateOf(client.now()) }
            LaunchedEffect(p) {
                while (p.playing) { now = client.now(); delay(250) }
                now = client.now()
            }
            val raw = p.position(now)
            val pos = if (dur > 0) (if (media.looped) raw % dur else minOf(raw, dur)) else raw
            val ended = dur > 0 && !media.looped && raw >= dur
            val playing = p.playing && !ended
            var drag by remember { mutableStateOf<Float?>(null) }
            fun seek(ms: Long) = client.send(cmd("media_seek", "ms" to ms.coerceIn(0, if (dur > 0) dur else Long.MAX_VALUE), "audio" to t.audio))

            Column {
                Slider(
                    value = drag ?: pos.toFloat(),
                    onValueChange = { drag = it },
                    onValueChangeFinished = { drag?.let { seek(it.toLong()) }; drag = null },
                    valueRange = 0f..maxOf(1f, dur.toFloat()),
                    enabled = dur > 0,
                    colors = SliderDefaults.colors(thumbColor = Color.White, activeTrackColor = C.live, inactiveTrackColor = C.s3),
                )
                Row {
                    Text(fmtTime(drag?.toLong() ?: pos), color = C.mu, fontSize = 13.sp, modifier = Modifier.weight(1f))
                    if (media.looped) Icon(Icons.Filled.Repeat, "Em loop", tint = C.mu, modifier = Modifier.size(16.dp).padding(end = 4.dp))
                    Text(if (dur > 0) fmtTime(dur) else "", color = C.mu, fontSize = 13.sp)
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                RoundButton("−10", 64) { seek(pos - 10_000) }
                Spacer(Modifier.width(26.dp))
                Box(
                    Modifier.size(84.dp).clip(CircleShape).background(C.pr).clickable {
                        if (ended) {
                            seek(0)
                            client.send(cmd("media_play", "audio" to t.audio))
                        } else client.send(cmd(if (p.playing) "media_pause" else "media_play", "audio" to t.audio))
                    },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        if (playing) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                        if (playing) "Pausar" else "Tocar", tint = Color.White, modifier = Modifier.size(44.dp),
                    )
                }
                Spacer(Modifier.width(26.dp))
                RoundButton("+10", 64) { seek(pos + 10_000) }
            }

            var vol by remember(p.volume) { mutableFloatStateOf(p.volume.toFloat()) }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                IconButton(onClick = { client.send(cmd("media_mute", "muted" to !p.muted, "audio" to t.audio)) }) {
                    Icon(
                        if (p.muted) Icons.AutoMirrored.Filled.VolumeOff else Icons.AutoMirrored.Filled.VolumeUp,
                        if (p.muted) "Ligar o som" else "Tirar o som", tint = if (p.muted) C.live else C.tx,
                    )
                }
                Slider(
                    value = vol, onValueChange = { vol = it }, valueRange = 0f..100f, modifier = Modifier.weight(1f),
                    onValueChangeFinished = { client.send(cmd("media_volume", "volume" to vol.toInt(), "audio" to t.audio)) },
                    colors = SliderDefaults.colors(thumbColor = Color.White, activeTrackColor = C.tx, inactiveTrackColor = C.s3),
                )
                Text(if (p.muted) "mudo" else "${vol.toInt()}%", color = C.mu, fontSize = 13.sp, modifier = Modifier.width(44.dp))
            }
            Text(
                "O som sai no computador (mesa de som)",
                color = C.dim, fontSize = 12.sp, modifier = Modifier.fillMaxWidth().padding(top = 0.dp),
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
        }
        Button(
            onClick = { client.send(cmd(if (t.audio) "stop_audio" else "clear_media")) },
            modifier = Modifier.fillMaxWidth().height(44.dp),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.buttonColors(containerColor = C.s2, contentColor = C.live),
        ) { Text(if (t.audio) "Parar a música" else "Parar e limpar a tela", fontWeight = FontWeight.SemiBold, fontSize = 15.sp) }
    }
}

@Composable
private fun RoundButton(label: String, size: Int, onClick: () -> Unit) {
    Box(
        Modifier.size(size.dp).clip(CircleShape).background(C.s2).clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Text(label, fontWeight = FontWeight.Bold, fontSize = 18.sp) }
}

/** Selo vermelho "NO TELÃO". */
@Composable
fun OnAirBadge() {
    Text(
        "● NO TELÃO", color = C.live, fontSize = 12.sp, fontWeight = FontWeight.Bold,
        modifier = Modifier.clip(RoundedCornerShape(99.dp)).background(C.live.copy(alpha = 0.15f)).padding(horizontal = 12.dp, vertical = 6.dp),
    )
}

/**
 * "Tocando agora": abre ao tocar numa mídia do celular. Mostra o que vai ao
 * telão, o controle do player e a fila de envio.
 */
@Composable
fun NowPlayingScreen(client: LumenClient, s: LiveState, onBack: () -> Unit) {
    BackHandler(onBack = onBack)
    val ctx = LocalContext.current
    val jobs by client.uploads.jobs.collectAsStateWithLifecycle()
    val direct by PhoneVideo.current.collectAsStateWithLifecycle()
    val t = target(s)
    // Pediu para projetar e ainda está indo para o computador.
    val pending = jobs.lastOrNull { it.then == Uploads.Then.Project && it.status != Uploads.Status.Done }
    val sending = jobs.firstOrNull { it.status == Uploads.Status.Sending }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp, 8.dp, 16.dp, 24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Voltar") }
            Text("Tocando agora", fontSize = 24.sp, fontWeight = FontWeight.ExtraBold, modifier = Modifier.weight(1f))
            if (t != null && pending == null) OnAirBadge()
        }

        // Prévia: o arquivo do celular (nítido, sem baixar) ou a miniatura do computador.
        Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(18.dp)).background(C.s2)) {
            val title: String
            if (pending != null) {
                title = pending.file.name
                PhoneThumb(pending.file, Modifier.fillMaxSize(), ContentScale.Crop, px = 720)
                Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.55f)), contentAlignment = Alignment.Center) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            if (pending.status == Uploads.Status.Failed) "Não foi" else "Indo para o telão…",
                            color = Color.White, fontWeight = FontWeight.Bold, fontSize = 16.sp,
                        )
                        if (pending.status != Uploads.Status.Failed) {
                            Text("${(pending.progress * 100).toInt()}%", color = C.prL, fontWeight = FontWeight.ExtraBold, fontSize = 28.sp)
                        } else {
                            TextButton(onClick = { client.uploads.retry(ctx.contentResolver, pending.id) }) { Text("Tentar de novo") }
                        }
                    }
                }
            } else if (t != null) {
                val m = t.media
                title = t.title
                val local = direct?.takeIf { m.onPhone } ?: client.uploads.phoneFileOf(m.id)
                when {
                    m.kind == "audio" -> Box(
                        Modifier.fillMaxSize().background(Brush.linearGradient(listOf(C.pr.copy(alpha = 0.5f), C.s2))),
                        contentAlignment = Alignment.Center,
                    ) { Icon(Icons.Filled.MusicNote, null, tint = Color.White, modifier = Modifier.size(64.dp)) }
                    local != null -> PhoneThumb(local, Modifier.fillMaxSize(), ContentScale.Fit, px = 720)
                    else -> NetImage(
                        (if (m.kind == "image") m.file else m.thumb)?.let { mediaUrl(client.host, it) },
                        Modifier.fillMaxSize(), ContentScale.Fit,
                    )
                }
            } else {
                title = ""
                Text(
                    "Nada tocando. Toque numa foto, vídeo ou música para pôr no telão.",
                    color = C.mu, modifier = Modifier.align(Alignment.Center).padding(24.dp),
                )
            }
            if (title.isNotBlank()) {
                Text(
                    title, color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.fillMaxWidth()
                        .background(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0.6f), Color.Transparent)))
                        .padding(16.dp, 14.dp, 16.dp, 20.dp),
                )
            }
        }

        if (pending == null) MediaControls(client, s)

        sending?.let { j ->
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(C.s1).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Icon(Icons.Filled.CloudUpload, null, tint = C.prL)
                    Text(if (j.temporary) "Enviando para o telão" else "Salvando no computador", fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    Text("${(j.progress * 100).toInt()}%", color = C.prL, fontWeight = FontWeight.ExtraBold)
                }
                LinearProgressIndicator(
                    progress = { j.progress }, modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(99.dp)),
                    color = C.pr, trackColor = C.s3,
                )
                Text(
                    "${j.file.name} · ${fmtSize(j.file.size)}\nPode sair desta tela: o envio continua sozinho.",
                    color = C.mu, fontSize = 13.sp,
                )
            }
        }

        if (jobs.isNotEmpty()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("FILA DO CELULAR", color = C.dim, fontSize = 12.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = 1.5.sp, modifier = Modifier.weight(1f))
                if (jobs.any { it.status == Uploads.Status.Done || it.status == Uploads.Status.Failed }) {
                    TextButton(onClick = { client.uploads.clearDone() }) { Text("Limpar", fontSize = 13.sp) }
                }
            }
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(C.s1).padding(vertical = 6.dp),
            ) {
                jobs.asReversed().take(30).forEach { j -> QueueRow(j) { client.uploads.retry(ctx.contentResolver, j.id) } }
            }
        }
    }
}

@Composable
private fun QueueRow(j: Uploads.Job, onRetry: () -> Unit) {
    val kind = when (j.file.kind) { "video" -> "Vídeo"; "audio" -> "Música"; else -> "Foto" }
    Row(Modifier.fillMaxWidth().padding(16.dp, 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("$kind · ${j.file.name}", maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f), fontSize = 15.sp)
        Spacer(Modifier.width(10.dp))
        when (j.status) {
            Uploads.Status.Done -> Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Filled.CheckCircle, null, tint = C.ok, modifier = Modifier.size(16.dp))
                Text(" salvo", color = C.ok, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            }
            Uploads.Status.Sending -> Text("${(j.progress * 100).toInt()}%", color = C.prL, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            Uploads.Status.Waiting -> Text("aguardando", color = C.mu, fontSize = 14.sp)
            Uploads.Status.Failed -> TextButton(onClick = onRetry) { Text("falhou · tentar", color = C.live, fontSize = 14.sp) }
        }
    }
}

fun fmtSize(bytes: Long): String = when {
    bytes >= 1_000_000_000 -> "%.1f GB".format(bytes / 1e9)
    bytes >= 1_000_000 -> "%.1f MB".format(bytes / 1e6)
    else -> "${maxOf(1, bytes / 1000)} KB"
}.replace('.', ',')
