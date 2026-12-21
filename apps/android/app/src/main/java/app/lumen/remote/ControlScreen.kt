package app.lumen.remote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.automirrored.filled.MenuBook
import androidx.compose.material.icons.filled.LinkOff
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.PermMedia
import androidx.compose.material.icons.filled.Slideshow
import androidx.compose.material.icons.filled.Tv
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

private enum class Tab(val label: String, val icon: ImageVector) {
    Live("Ao vivo", Icons.Filled.Slideshow),
    Service("Culto", Icons.AutoMirrored.Filled.List),
    Songs("Músicas", Icons.Filled.MusicNote),
    Bible("Bíblia", Icons.AutoMirrored.Filled.MenuBook),
    Media("Mídia", Icons.Filled.PermMedia),
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ControlScreen(client: LumenClient, onDisconnect: () -> Unit, onUseAsScreen: (String) -> Unit, onCamera: () -> Unit) {
    val state by client.state.collectAsStateWithLifecycle()
    val status by client.status.collectAsStateWithLifecycle()
    val general by client.general.collectAsStateWithLifecycle()
    val outputs by client.outputs.collectAsStateWithLifecycle()
    val error by client.errors.collectAsStateWithLifecycle()
    val needsPin by client.needsPin.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableStateOf(Tab.Live) }
    var menu by remember { mutableStateOf(false) }
    var pickScreen by remember { mutableStateOf(false) }
    val snack = remember { SnackbarHostState() }

    LaunchedEffect(error) {
        error?.let {
            snack.showSnackbar(it)
            client.clearError()
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = C.s1),
                title = {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Box(
                            Modifier.size(9.dp).background(
                                when (status) {
                                    LumenClient.Status.Online -> C.ok
                                    LumenClient.Status.Connecting -> C.warn
                                    LumenClient.Status.Offline -> C.live
                                },
                                CircleShape,
                            ),
                        )
                        Column {
                            Text(
                                general.churchName.ifBlank { general.computerName.ifBlank { client.host.name } },
                                fontSize = 17.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                when (status) {
                                    LumenClient.Status.Online -> "Conectado · ${client.host.address}"
                                    LumenClient.Status.Connecting -> "Conectando…"
                                    LumenClient.Status.Offline -> "Sem conexão · tentando de novo"
                                },
                                fontSize = 12.sp, color = C.mu,
                            )
                        }
                    }
                },
                actions = {
                    IconButton(onClick = onCamera) { Icon(Icons.Filled.Videocam, "Transmitir a câmera") }
                    IconButton(onClick = { pickScreen = true }) { Icon(Icons.Filled.Tv, "Usar como tela") }
                    IconButton(onClick = { menu = true }) { Icon(Icons.Filled.MoreVert, "Mais") }
                    DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                        DropdownMenuItem(
                            text = { Text("Usar este celular como tela") },
                            leadingIcon = { Icon(Icons.Filled.Tv, null) },
                            onClick = { menu = false; pickScreen = true },
                        )
                        DropdownMenuItem(
                            text = { Text("Transmitir a câmera") },
                            leadingIcon = { Icon(Icons.Filled.Videocam, null) },
                            onClick = { menu = false; onCamera() },
                        )
                        DropdownMenuItem(
                            text = { Text("Trocar de computador") },
                            leadingIcon = { Icon(Icons.Filled.LinkOff, null) },
                            onClick = { menu = false; onDisconnect() },
                        )
                    }
                },
            )
        },
        bottomBar = {
            NavigationBar(containerColor = C.s1) {
                Tab.entries.forEach { t ->
                    NavigationBarItem(
                        selected = tab == t,
                        onClick = { tab = t },
                        icon = { Icon(t.icon, null) },
                        label = { Text(t.label, fontSize = 11.sp) },
                    )
                }
            }
        },
        snackbarHost = { SnackbarHost(snack) },
    ) { pad ->
        Column(Modifier.fillMaxSize().padding(pad)) {
        UpdateBanner(client)
        Box(Modifier.fillMaxSize()) {
            val s = state
            if (needsPin) {
                PairScreen(client)
            } else if (s == null) {
                Text("Carregando…", color = C.mu, modifier = Modifier.align(Alignment.Center))
            } else when (tab) {
                Tab.Live -> LiveTab(client, s)
                Tab.Service -> ServiceTab(client, s)
                Tab.Songs -> SongsTab(client)
                Tab.Bible -> BibleTab(client)
                Tab.Media -> MediaTab(client)
            }
        }
        }
    }

    if (pickScreen) {
        AlertDialog(
            onDismissRequest = { pickScreen = false },
            title = { Text("Usar como tela") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("O celular mostra a tela escolhida (bom para retorno do pregador ou dos músicos). Para voltar ao controle, use o botão voltar.",
                        color = C.mu, fontSize = 14.sp)
                    // Telas pela rede primeiro: foram criadas para isso.
                    outputs.sortedByDescending { it.network }.forEach { o ->
                        TextButton(onClick = { pickScreen = false; onUseAsScreen(o.id) }, modifier = Modifier.fillMaxWidth()) {
                            Text("${o.name} · ${roleLabel(o.role)}", modifier = Modifier.fillMaxWidth())
                        }
                    }
                }
            },
            confirmButton = { TextButton(onClick = { pickScreen = false }) { Text("Cancelar") } },
        )
    }
}

fun roleLabel(role: String) = when (role) {
    "preacher" -> "Pregador"
    "technical" -> "Técnico"
    else -> "Apresentação"
}
