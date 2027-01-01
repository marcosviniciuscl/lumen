package app.lumen.remote

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.LinkOff
import androidx.compose.material.icons.outlined.Analytics
import androidx.compose.material.icons.outlined.DesktopWindows
import androidx.compose.material.icons.outlined.Mic
import androidx.compose.material.icons.outlined.Sensors
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Aba "Mais" (prancha 11e). Músico e pregador veem só o que a função deles usa. */
@Composable
fun MoreTab(
    client: LumenClient, s: LiveState, access: Access, onUse: (Mode) -> Unit, onDisconnect: () -> Unit, onService: () -> Unit,
) {
    var page by rememberSaveable { mutableStateOf("") }
    val role by client.role.collectAsStateWithLifecycle()
    if (page == "screen") {
        ScreenSetup(client, access, onBack = { page = "" }, onStart = { onUse(Mode.Screen) })
        return
    }
    var message by remember { mutableStateOf(false) }
    val full = access == Access.Full

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenTitle("Mais")
        Column(Modifier.padding(16.dp, 0.dp, 16.dp, 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (full) {
                PreachTimer(client, s)
                MenuRow(Icons.AutoMirrored.Filled.List, C.warn, "Culto", "A ordem do culto e o que foi projetado") { onService() }
                Interactives(client, s)
                MenuRow(Icons.Outlined.DesktopWindows, C.ok, "Telas", "Usar este celular como tela") { page = "screen" }
                MenuRow(
                    Icons.Outlined.Mic, C.live, "Mensagem ao pregador",
                    s.stage.message?.let { "Na tela dele: ${it.text}" } ?: "Enviar alerta discreto",
                ) { message = true }
                MenuRow(Icons.Outlined.Sensors, C.live, "Câmera do celular", "Mostrar a imagem do celular no telão") { onUse(Mode.Camera) }
            } else if (access == Access.Preacher) {
                MenuRow(Icons.Outlined.DesktopWindows, C.warn, "Retorno do pregador", "Usar este celular como retorno") { page = "screen" }
            }
            val ctx = LocalContext.current
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(C.s1).padding(18.dp, 8.dp)) {
                Toggle("Manter a tela acesa", AwakePref.on(ctx)) { AwakePref.set(ctx, it) }
                Text(
                    "Com o Lumen aberto, o celular não escurece nem bloqueia sozinho. Gasta mais bateria.",
                    color = C.mu, fontSize = 13.sp, modifier = Modifier.padding(bottom = 8.dp),
                )
            }
            MenuRow(Icons.Filled.LinkOff, C.mu, "Trocar de computador",
                listOfNotNull("Conectado a ${client.computer.name}", roleLabel(role)?.let { "função: $it" }).joinToString(" · ")) { onDisconnect() }
            if (!full) Text(
                "O que aparece aqui depende da função deste celular. Quem muda é o computador, em Configurações › Controle remoto.",
                color = C.mu, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 4.dp),
            )
            Text(
                "Lumen Remote ${BuildConfig.VERSION_NAME}", color = C.dim, fontSize = 12.sp,
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp), textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
        }
    }

    if (message) {
        var text by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { message = false },
            title = { Text("Mensagem ao pregador") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Aparece só no retorno do pregador (o telão não mostra).", color = C.mu, fontSize = 14.sp)
                    s.stage.message?.let { Text("Na tela agora: ${it.text}", color = C.warn, fontSize = 14.sp) }
                    OutlinedTextField(value = text, onValueChange = { text = it }, placeholder = { Text("Ex.: Faltam 5 minutos") })
                }
            },
            confirmButton = {
                TextButton(enabled = text.isNotBlank(), onClick = {
                    client.send(cmd("stage_message", "text" to text.trim())); message = false
                }) { Text("Enviar") }
            },
            dismissButton = {
                if (s.stage.message != null) TextButton(onClick = { client.send(cmd("clear_stage_message")); message = false }) { Text("Apagar a atual") }
                else TextButton(onClick = { message = false }) { Text("Cancelar") }
            },
        )
    }
}

/** Aba "Pregação" do pregador: a mensagem do operador, o que está no telão e o cronômetro. */
@Composable
fun PreachTab(client: LumenClient, s: LiveState) {
    val general by client.general.collectAsStateWithLifecycle()
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenTitle("Pregação") { LatencyPill(client) }
        Column(Modifier.padding(16.dp, 0.dp, 16.dp, 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            s.stage.message?.let {
                Text(
                    it.text, color = C.warn, fontSize = 18.sp, fontWeight = FontWeight.Bold,
                    modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(C.warn.copy(alpha = 0.14f)).padding(16.dp),
                )
            }
            StagePreview(client.host, s, general.text)
            PreachTimer(client, s)
        }
    }
}

/** Cartão do cronômetro da pregação. */
@Composable
fun PreachTimer(client: LumenClient, s: LiveState) {
    var goal by remember { mutableStateOf(false) }
    val onGoal = { goal = true }
    val t = s.stage.preach
    var now by remember { mutableLongStateOf(client.now()) }
    LaunchedEffect(t) {
        while (t.running) { now = client.now(); delay(500) }
        now = client.now()
    }
    val el = t.elapsed(now)
    val over = t.goalMs > 0 && el > t.goalMs
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(C.s1).padding(20.dp, 18.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        SectionLabel("Cronômetro da pregação")
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                clockDur(el), fontSize = 54.sp, fontWeight = FontWeight.ExtraBold, modifier = Modifier.weight(1f),
                color = when { over -> C.live; t.running || el > 0 -> C.warn; else -> C.mu },
            )
            FlatButton(if (t.running) "Pausar" else if (el > 0) "Continuar" else "Iniciar", Modifier.width(118.dp)) {
                client.send(cmd(if (t.running) "preach_pause" else "preach_start"))
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                if (t.goalMs > 0) "meta ${clockDur(t.goalMs)}" else "sem meta", color = C.mu, fontSize = 15.sp,
                modifier = Modifier.clickable(onClick = onGoal).weight(1f),
            )
            TextButton(onClick = onGoal) { Text("Meta", color = C.prL) }
            TextButton(onClick = { client.send(cmd("preach_reset")) }, enabled = el > 0) { Text("Zerar", color = if (el > 0) C.prL else C.dim) }
        }
    }
    if (goal) {
        var min by remember { mutableStateOf((s.stage.preach.goalMs / 60000).takeIf { it > 0 }?.toString() ?: "") }
        AlertDialog(
            onDismissRequest = { goal = false },
            title = { Text("Meta da pregação") },
            text = {
                OutlinedTextField(
                    value = min, onValueChange = { v -> min = v.filter { it.isDigit() }.take(3) }, singleLine = true,
                    label = { Text("Minutos (0 = sem meta)") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                )
            },
            confirmButton = {
                TextButton(onClick = { client.send(cmd("set_preach_goal", "minutes" to (min.toIntOrNull() ?: 0))); goal = false }) { Text("Salvar") }
            },
            dismissButton = { TextButton(onClick = { goal = false }) { Text("Cancelar") } },
        )
    }
}

/** "Manter a tela acesa" ao controlar (guardada no celular): o aparelho não escurece nem bloqueia sozinho. */
object AwakePref {
    private fun p(c: Context) = c.getSharedPreferences("lumen", Context.MODE_PRIVATE)
    private var value by mutableStateOf<Boolean?>(null)
    fun on(c: Context): Boolean = value ?: p(c).getBoolean("control_keep_on", true)
    fun set(c: Context, v: Boolean) {
        value = v
        p(c).edit().putBoolean("control_keep_on", v).apply()
    }
}

// ---------- Usar como tela (prancha 11f) ----------

/** Opções do modo tela (guardadas no celular). */
object ScreenPrefs {
    private fun p(c: Context) = c.getSharedPreferences("lumen", Context.MODE_PRIVATE)
    fun keepOn(c: Context) = p(c).getBoolean("screen_keep_on", true)
    fun landscape(c: Context) = p(c).getBoolean("screen_landscape", true)
    fun bright(c: Context) = p(c).getBoolean("screen_bright", false)
    fun role(c: Context, default: String = "preacher") = p(c).getString("screen_role", default) ?: default
    fun set(c: Context, key: String, v: Boolean) = p(c).edit().putBoolean(key, v).apply()
    fun setRole(c: Context, v: String) = p(c).edit().putString("screen_role", v).apply()

    /** Id fixo da tela deste aparelho no computador (`cel-…`): voltar ao modo tela não cria outra. */
    fun screenId(c: Context): String = p(c).getString("screen_id", null) ?: ("cel-" + java.util.UUID.randomUUID().toString().take(8)).also {
        p(c).edit().putString("screen_id", it).apply()
    }
}

private data class RoleCard(val role: String, val icon: ImageVector, val color: Color, val title: String, val detail: String)

private val ROLES = listOf(
    RoleCard("presentation", Icons.Outlined.DesktopWindows, C.prL, "Apresentação", "Igual ao telão — para TV extra, hall, berçário"),
    RoleCard("preacher", Icons.Outlined.Mic, C.warn, "Retorno do pregador", "Versículo, anotações, cronômetro e mensagens"),
    RoleCard("technical", Icons.Outlined.Analytics, C.live, "Retorno técnico", "Estatísticas, latência e fila do culto"),
)

/** [onDisconnect]: com a função "Só tela" não há aba Mais; trocar de computador fica aqui. */
@Composable
fun ScreenSetup(
    client: LumenClient, access: Access, onBack: () -> Unit, onStart: (String) -> Unit, onDisconnect: (() -> Unit)? = null,
) {
    BackHandler(onBack = onBack)
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    // Pregador: só o retorno dele.
    val roles = if (access == Access.Preacher) ROLES.filter { it.role == "preacher" } else ROLES
    val last = ScreenPrefs.role(ctx, if (access == Access.Screen) "presentation" else "preacher")
    var chosen by remember { mutableStateOf(last.takeIf { r -> roles.any { it.role == r } } ?: roles.first().role) }
    var keepOn by remember { mutableStateOf(ScreenPrefs.keepOn(ctx)) }
    var landscape by remember { mutableStateOf(ScreenPrefs.landscape(ctx)) }
    var bright by remember { mutableStateOf(ScreenPrefs.bright(ctx)) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    fun start() {
        busy = true
        error = null
        scope.launch {
            try {
                val id = client.registerScreen(ctx, chosen)
                ScreenPrefs.setRole(ctx, chosen)
                onStart(id)
            } catch (e: LumenException) {
                error = e.message
            } finally {
                busy = false
            }
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenTitle("Usar este aparelho como tela", onBack = onBack)
        Column(Modifier.padding(20.dp, 0.dp, 16.dp, 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(
                "O aparelho aparece em “Telas e saídas” no computador e recebe o conteúdo pela rede.",
                color = C.mu, fontSize = 15.sp,
            )
            SectionLabel("Função desta tela", modifier = Modifier.padding(top = 8.dp))
            roles.forEach { rc ->
                val on = chosen == rc.role
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(C.s1)
                        .then(if (on) Modifier.border(2.dp, rc.color, RoundedCornerShape(16.dp)) else Modifier)
                        .clickable { chosen = rc.role }
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(Modifier.size(36.dp).clip(RoundedCornerShape(10.dp)).background(rc.color.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
                        Icon(rc.icon, null, tint = rc.color, modifier = Modifier.size(20.dp))
                    }
                    Column(Modifier.weight(1f)) {
                        Text(rc.title, fontWeight = FontWeight.Bold, fontSize = 15.sp, color = C.tx)
                        Text(rc.detail, color = C.mu, fontSize = 13.sp)
                    }
                    Box(
                        Modifier.size(20.dp).clip(CircleShape).background(if (on) rc.color else C.s3),
                        contentAlignment = Alignment.Center,
                    ) { if (on) Box(Modifier.size(8.dp).clip(CircleShape).background(Color.White)) }
                }
            }

            SectionLabel("Opções", modifier = Modifier.padding(top = 8.dp))
            Toggle("Manter tela sempre ligada", keepOn) { keepOn = it; ScreenPrefs.set(ctx, "screen_keep_on", it) }
            Toggle("Tela cheia e girar para paisagem", landscape) { landscape = it; ScreenPrefs.set(ctx, "screen_landscape", it) }
            Toggle("Brilho máximo durante o culto", bright) { bright = it; ScreenPrefs.set(ctx, "screen_bright", it) }

            error?.let { Text(it, color = C.live, fontSize = 14.sp) }
            FlatButton(
                if (busy) "Ativando…" else "Ativar modo tela", Modifier.fillMaxWidth().padding(top = 8.dp).height(48.dp), primary = true,
                icon = Icons.Outlined.DesktopWindows, enabled = !busy,
            ) { start() }
            onDisconnect?.let { TextButton(onClick = it, modifier = Modifier.fillMaxWidth()) { Text("Trocar de computador", color = C.mu) } }
            Text(
                "Funciona também em Android TV, TV Box e projetor com Android.", color = C.dim, fontSize = 13.sp,
                modifier = Modifier.fillMaxWidth(), textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
        }
    }
}

@Composable
private fun Toggle(label: String, on: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().clickable { onChange(!on) }.padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(label, fontSize = 15.sp, modifier = Modifier.weight(1f))
        Switch(
            checked = on, onCheckedChange = onChange,
            colors = SwitchDefaults.colors(checkedTrackColor = C.pr, checkedThumbColor = Color.White, uncheckedTrackColor = C.s2, uncheckedThumbColor = Color.White, uncheckedBorderColor = C.s2),
        )
    }
}

/** Contagem, quiz e sorteio (montados no computador, em Interativos). */
@Composable
private fun Interactives(client: LumenClient, s: LiveState) {
    val it = s.interactive
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(C.s1).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SectionLabel("Interativos", modifier = Modifier.weight(1f))
            if (it.showing != null) TextButton(onClick = { client.send(cmd("interactive_show", "what" to null)) }) { Text("Tirar do telão", color = C.live) }
        }
        Text("Contagem regressiva", fontWeight = FontWeight.Bold, fontSize = 16.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(5, 10, 15, 30).forEach { m ->
                Pill("$m min", on = false, modifier = Modifier.weight(1f)) {
                    client.send(cmd("countdown_start", "seconds" to m * 60, "title" to (it.countdown?.title?.ifBlank { null } ?: "O culto começa em")))
                }
            }
        }
        it.quiz?.let { q ->
            Text("Quiz: ${q.def.title} · pergunta ${q.index + 1} de ${q.def.questions.size} · ${q.names.size} celulares", fontWeight = FontWeight.Bold, fontSize = 16.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FlatButton("Resposta", Modifier.weight(1f), enabled = !q.reveal) { client.send(cmd("quiz_reveal")) }
                FlatButton("Ranking", Modifier.weight(1f)) { client.send(cmd("quiz_ranking", "on" to !q.ranking)) }
                FlatButton("Próxima", Modifier.weight(1f), primary = true) { client.send(cmd("quiz_next")) }
            }
        }
        it.raffle?.let { r ->
            Text("Sorteio: ${r.picked.lastOrNull() ?: "—"} · faltam ${r.pool.size}", fontWeight = FontWeight.Bold, fontSize = 16.sp)
            FlatButton("Sortear de novo", Modifier.fillMaxWidth(), enabled = r.pool.isNotEmpty(), color = C.warn, textColor = Color.Black) {
                client.send(cmd("raffle_pick"))
            }
        }
        if (it.quiz == null && it.raffle == null) Text("Quiz e sorteio: monte no computador, em Interativos.", color = C.mu, fontSize = 13.sp)
    }
}
