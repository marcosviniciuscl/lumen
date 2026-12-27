package app.lumen.remote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.MenuBook
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Videocam
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

private enum class Tab(val label: String, val icon: ImageVector) {
    Live("Ao vivo", Icons.Outlined.PlayArrow),
    Bible("Bíblia", Icons.AutoMirrored.Outlined.MenuBook),
    Scenes("Cenas", Icons.Outlined.Videocam),
    Media("Mídia", Icons.Outlined.Image),
    More("Mais", Icons.Outlined.Settings),
}

/**
 * Telas do app conectado (prancha 11b–11e): cada aba tem o próprio título, sem barra no topo.
 * A Bíblia fica sempre na barra, no lugar do Culto (pedido do usuário; as pranchas mostram o
 * Culto), que abre pelo Mais.
 */
@Composable
fun ControlScreen(client: LumenClient, onDisconnect: () -> Unit, onUseAsScreen: (String) -> Unit, onCamera: () -> Unit) {
    val state by client.state.collectAsStateWithLifecycle()
    val error by client.errors.collectAsStateWithLifecycle()
    val notice by client.notices.collectAsStateWithLifecycle()
    val needsPin by client.needsPin.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableStateOf(Tab.Live) }
    val outputs by client.outputs.collectAsStateWithLifecycle()
    // A aba Cenas só aparece com algum telão seguindo as cenas (prancha 11l).
    val scenes = outputs.any { it.scenes }
    val tabs = Tab.entries.filter { scenes || it != Tab.Scenes }
    var serviceOpen by rememberSaveable { mutableStateOf(false) }
    // O que a aba Bíblia mostrava: trocar de aba e voltar não sai de onde estava.
    val bible = remember { BibleUi() }
    val snack = remember { SnackbarHostState() }

    LaunchedEffect(error) {
        error?.let {
            snack.showSnackbar(it)
            client.clearError()
        }
    }
    LaunchedEffect(notice) {
        notice?.let {
            client.clearNotice()
            snack.showSnackbar(it)
        }
    }

    Scaffold(
        containerColor = C.bg,
        bottomBar = {
            NavigationBar(containerColor = C.s1) {
                tabs.forEach { t ->
                    NavigationBarItem(
                        selected = tab == t,
                        onClick = { tab = t; serviceOpen = false },
                        icon = { Icon(t.icon, null) },
                        label = { Text(t.label, fontSize = 12.sp, fontWeight = if (tab == t) FontWeight.Bold else FontWeight.Normal) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = C.prL, selectedTextColor = C.tx, indicatorColor = C.pr.copy(alpha = 0.22f),
                            unselectedIconColor = C.mu, unselectedTextColor = C.mu,
                        ),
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
                    PairScreen(client, onDisconnect)
                } else if (s == null) {
                    Waiting(client, onDisconnect, Modifier.align(Alignment.Center))
                } else if (serviceOpen) {
                    androidx.activity.compose.BackHandler { serviceOpen = false }
                    ServiceTab(client, s)
                } else when (if (tab in tabs) tab else Tab.Live) {
                    Tab.Live -> LiveTab(client, s)
                    Tab.Bible -> BibleTab(client, bible)
                    Tab.Scenes -> ScenesTab(client, s)
                    Tab.Media -> MediaTab(client)
                    Tab.More -> MoreTab(
                        client, s, onUseAsScreen = onUseAsScreen, onCamera = onCamera, onDisconnect = onDisconnect,
                        onService = { serviceOpen = true },
                    )
                }
            }
        }
    }
}

/**
 * Ainda sem o estado do computador. Se ele não responde no endereço guardado, o app o procura na
 * rede ([AppModel]); sempre dá para escolher outro (rede que bloqueia a busca: digitar o IP).
 */
@Composable
private fun Waiting(client: LumenClient, onDisconnect: () -> Unit, modifier: Modifier = Modifier) {
    val status by client.status.collectAsStateWithLifecycle()
    // Conectando pela primeira vez não é problema: só avisa depois de falhar.
    var lost by remember { mutableStateOf(false) }
    LaunchedEffect(status) { if (status == LumenClient.Status.Offline) lost = true }
    Column(
        modifier.padding(32.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        CircularProgressIndicator(strokeWidth = 3.dp)
        if (lost) {
            Text("Procurando ${client.computer.name} na rede…", fontSize = 17.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
            Text(
                "Ele não respondeu em ${client.host.address}. Veja se o Lumen está aberto e se o celular está na mesma rede do computador.",
                color = C.mu, textAlign = TextAlign.Center,
            )
        } else {
            Text("Conectando…", color = C.mu)
        }
        TextButton(onClick = onDisconnect) { Text("Escolher outro computador") }
    }
}

fun roleLabel(role: String) = when (role) {
    "preacher" -> "Pregador"
    "technical" -> "Técnico"
    else -> "Apresentação"
}
