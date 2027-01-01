package app.lumen.remote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.MenuBook
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.MusicNote
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Timer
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

enum class Tab(val label: String, val icon: ImageVector) {
    Live("Ao vivo", Icons.Outlined.PlayArrow),
    Songs("Músicas", Icons.Outlined.MusicNote),
    Preach("Pregação", Icons.Outlined.Timer),
    Bible("Bíblia", Icons.AutoMirrored.Outlined.MenuBook),
    Scenes("Cenas", Icons.Outlined.Videocam),
    Media("Mídia", Icons.Outlined.Image),
    More("Mais", Icons.Outlined.Settings),
}

/** As abas de cada função. Cenas só aparece com "Usar cenas" ligado e algum telão seguindo as cenas (prancha 11l). */
fun tabsFor(access: Access, scenes: Boolean): List<Tab> = when (access) {
    Access.Musician -> listOf(Tab.Live, Tab.Songs, Tab.More)
    Access.Preacher -> listOf(Tab.Preach, Tab.Bible, Tab.More)
    else -> listOfNotNull(Tab.Live, Tab.Bible, Tab.Scenes.takeIf { scenes }, Tab.Media, Tab.More)
}

/**
 * Telas do app conectado (prancha 11b–11e): cada aba tem o próprio título, sem barra no topo.
 * A Bíblia fica sempre na barra, no lugar do Culto (pedido do usuário; as pranchas mostram o
 * Culto), que abre pelo Mais. A função do aparelho ([access]) diz que abas existem.
 */
@Composable
fun ControlScreen(client: LumenClient, access: Access, onDisconnect: () -> Unit, onUse: (Mode) -> Unit) {
    val state by client.state.collectAsStateWithLifecycle()
    val error by client.errors.collectAsStateWithLifecycle()
    val notice by client.notices.collectAsStateWithLifecycle()
    var picked by rememberSaveable { mutableStateOf(Tab.Live) }
    val outputs by client.outputs.collectAsStateWithLifecycle()
    val tabs = tabsFor(access, scenes = state?.sceneSet?.on != false && outputs.any { it.scenes })
    // A aba aberta sumiu (função trocada no computador): vai para a primeira.
    val tab = if (picked in tabs) picked else tabs.first()
    var serviceOpen by rememberSaveable { mutableStateOf(false) }
    // O que a aba Bíblia mostrava: trocar de aba e voltar não sai de onde estava.
    val bible = remember { BibleUi() }
    val snack = remember { SnackbarHostState() }
    // O celular não bloqueia no meio da reunião (Mais › Manter a tela acesa).
    val view = LocalView.current
    val awake = AwakePref.on(LocalContext.current)
    DisposableEffect(view, awake) {
        view.keepScreenOn = awake
        onDispose { view.keepScreenOn = false }
    }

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
                        onClick = { picked = t; serviceOpen = false },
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
                // Função trocada: o que estava aberto (janelas, páginas) não continua.
                if (s == null) {
                    Waiting(client, onDisconnect, Modifier.align(Alignment.Center))
                } else key(access) {
                    if (serviceOpen && access == Access.Full) {
                        androidx.activity.compose.BackHandler { serviceOpen = false }
                        ServiceTab(client, s)
                    } else when (tab) {
                        Tab.Live -> LiveTab(client, s, access)
                        Tab.Songs -> SongsTab(client, s)
                        Tab.Preach -> PreachTab(client, s)
                        Tab.Bible -> BibleTab(client, bible, access)
                        Tab.Scenes -> ScenesTab(client, s)
                        Tab.Media -> MediaTab(client)
                        Tab.More -> MoreTab(client, s, access, onUse = onUse, onDisconnect = onDisconnect, onService = { serviceOpen = true })
                    }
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
fun Waiting(client: LumenClient, onDisconnect: () -> Unit, modifier: Modifier = Modifier) {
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
