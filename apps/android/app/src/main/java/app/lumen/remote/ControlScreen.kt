package app.lumen.remote

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.automirrored.outlined.MenuBook
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Videocam
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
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
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

private enum class Tab(val label: String, val icon: ImageVector) {
    Live("Ao vivo", Icons.Outlined.PlayArrow),
    Service("Culto", Icons.AutoMirrored.Filled.List),
    Bible("Bíblia", Icons.AutoMirrored.Outlined.MenuBook),
    Scenes("Cenas", Icons.Outlined.Videocam),
    Media("Mídia", Icons.Outlined.Image),
    More("Mais", Icons.Outlined.Settings),
}

/** Telas do app conectado (prancha 11b–11e): cada aba tem o próprio título, sem barra no topo. */
@Composable
fun ControlScreen(client: LumenClient, onDisconnect: () -> Unit, onUseAsScreen: (String) -> Unit, onCamera: () -> Unit) {
    val state by client.state.collectAsStateWithLifecycle()
    val error by client.errors.collectAsStateWithLifecycle()
    val notice by client.notices.collectAsStateWithLifecycle()
    val needsPin by client.needsPin.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableStateOf(Tab.Live) }
    val outputs by client.outputs.collectAsStateWithLifecycle()
    // Com algum telão seguindo as cenas, a aba Cenas entra no lugar da Bíblia (prancha 11l);
    // a Bíblia continua na busca do Culto e em Mais.
    val scenes = outputs.any { it.scenes }
    val tabs = Tab.entries.filter { if (scenes) it != Tab.Bible else it != Tab.Scenes }
    var bibleOpen by rememberSaveable { mutableStateOf(false) }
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
                        onClick = { tab = t; bibleOpen = false },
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
                    PairScreen(client)
                } else if (s == null) {
                    Text("Carregando…", color = C.mu, modifier = Modifier.align(Alignment.Center))
                } else if (bibleOpen) {
                    androidx.activity.compose.BackHandler { bibleOpen = false }
                    BibleTab(client)
                } else when (if (tab in tabs) tab else Tab.Live) {
                    Tab.Live -> LiveTab(client, s)
                    Tab.Service -> ServiceTab(client, s)
                    Tab.Bible -> BibleTab(client)
                    Tab.Scenes -> ScenesTab(client, s)
                    Tab.Media -> MediaTab(client)
                    Tab.More -> MoreTab(
                        client, s, onUseAsScreen = onUseAsScreen, onCamera = onCamera, onDisconnect = onDisconnect,
                        onBible = if (scenes) ({ bibleOpen = true }) else null,
                    )
                }
            }
        }
    }
}

fun roleLabel(role: String) = when (role) {
    "preacher" -> "Pregador"
    "technical" -> "Técnico"
    else -> "Apresentação"
}
