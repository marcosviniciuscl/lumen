package app.lumen.remote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronLeft
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Replay
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

@Composable
fun LiveTab(client: LumenClient, s: LiveState) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        val liveItem = s.item(s.live?.item)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("AO VIVO", color = C.live, fontWeight = FontWeight.ExtraBold, fontSize = 12.sp)
            Text(
                liveItem?.let { "${it.title} · ${(s.live?.slide ?: 0) + 1}/${it.slides.size}" } ?: "",
                color = C.mu, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
            )
            if (s.live != null || s.liveMedia != null) {
                OutlinedButton(onClick = { client.send(cmd("clear_live")) }, contentPadding = ButtonDefaults.TextButtonContentPadding) {
                    Text("Tirar tudo", fontSize = 12.sp)
                }
            }
        }
        StagePreview(client.host, s)

        // Anterior / próximo: os botões mais usados, grandes.
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            FilledTonalButton(onClick = { client.send(cmd("prev")) }, modifier = Modifier.weight(1f).height(64.dp)) {
                Icon(Icons.Filled.ChevronLeft, null); Text("Anterior", fontSize = 16.sp)
            }
            Button(onClick = { client.send(cmd("next")) }, modifier = Modifier.weight(1f).height(64.dp)) {
                Text("Próximo", fontSize = 16.sp); Icon(Icons.Filled.ChevronRight, null)
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("clear" to "Limpar", "background" to "Fundo", "logo" to "Logo", "black" to "Preto").forEach { (mode, label) ->
                val on = s.mode == mode
                Button(
                    onClick = { client.send(cmd("toggle_mode", "mode" to mode)) },
                    modifier = Modifier.weight(1f).height(46.dp),
                    contentPadding = ButtonDefaults.TextButtonContentPadding,
                    colors = ButtonDefaults.buttonColors(containerColor = if (on) C.live else C.s2, contentColor = if (on) Color.White else C.tx),
                ) { Text(label, fontSize = 13.sp) }
            }
        }

        // Vídeo ou música tocando: o mesmo controle de "Tocando agora".
        if (s.liveMedia?.kind == "video" || s.liveAudio != null) {
            Section(if (s.liveAudio != null && (s.liveMedia?.kind != "video" || s.playback.muted)) "Música" else "Vídeo no telão") {
                MediaControls(client, s, showTitle = true)
            }
        }

        Section("Próximo") {
            val p = s.previewSlide
            Text(
                p?.text?.takeIf { it.isNotBlank() } ?: "—",
                color = if (p == null) C.dim else C.tx, maxLines = 3, overflow = TextOverflow.Ellipsis,
            )
        }

        Section("Aviso na tela") {
            var text by remember { mutableStateOf("") }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = if (s.alert != null) s.alert.text else text,
                    onValueChange = { text = it },
                    enabled = s.alert == null,
                    singleLine = true,
                    placeholder = { Text("Ex.: Mãe do Pedro, ao berçário") },
                    modifier = Modifier.weight(1f),
                )
                Button(
                    onClick = {
                        if (s.alert != null) client.send(cmd("hide_alert"))
                        else if (text.isNotBlank()) { client.send(cmd("show_alert", "text" to text)); text = "" }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = if (s.alert != null) C.live else C.warn, contentColor = Color.Black),
                ) { Text(if (s.alert != null) "Remover" else "Exibir") }
            }
        }

        PreachSection(client, s)
    }
}

@Composable
fun Section(title: String, content: @Composable () -> Unit) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(C.s1).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(title.uppercase(), color = C.dim, fontSize = 11.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = 1.sp)
        content()
    }
}

@Composable
private fun PreachSection(client: LumenClient, s: LiveState) {
    val t = s.stage.preach
    var now by remember { mutableLongStateOf(client.now()) }
    LaunchedEffect(t) {
        while (t.running) { now = client.now(); delay(500) }
        now = client.now()
    }
    val el = t.elapsed(now)
    val over = t.goalMs > 0 && el > t.goalMs
    Section("Pregação") {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                clockDur(el), fontSize = 28.sp, fontWeight = FontWeight.ExtraBold,
                color = if (over) C.live else if (t.running) C.ok else C.mu, modifier = Modifier.weight(1f),
            )
            if (t.goalMs > 0) Text("meta ${t.goalMs / 60000} min", color = C.dim, fontSize = 12.sp)
            FilledIconButton(onClick = { client.send(cmd(if (t.running) "preach_pause" else "preach_start")) }) {
                Icon(if (t.running) Icons.Filled.Pause else Icons.Filled.PlayArrow, null)
            }
            IconButton(onClick = { client.send(cmd("preach_reset")) }) { Icon(Icons.Filled.Replay, "Zerar") }
        }
        var msg by remember { mutableStateOf("") }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(
                value = msg, onValueChange = { msg = it }, singleLine = true, modifier = Modifier.weight(1f),
                placeholder = { Text(s.stage.message?.let { "Na tela: ${it.text}" } ?: "Recado ao pregador") },
            )
            Button(onClick = {
                if (msg.isBlank() && s.stage.message != null) client.send(cmd("clear_stage_message"))
                else if (msg.isNotBlank()) { client.send(cmd("stage_message", "text" to msg)); msg = "" }
            }) { Text(if (msg.isBlank() && s.stage.message != null) "Apagar" else "Enviar") }
        }
    }
}
