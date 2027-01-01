package app.lumen.remote

import android.app.Application
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Botões de volume: na aba Ao vivo passam os slides (▲ próximo, ▼ anterior).
 * Quem estiver na tela liga o [handler]; sem ele o volume funciona normal.
 */
object VolumeKeys {
    @Volatile var handler: ((up: Boolean) -> Unit)? = null
}

class MainActivity : ComponentActivity() {
    private fun volume(code: Int) =
        VolumeKeys.handler != null && (code == android.view.KeyEvent.KEYCODE_VOLUME_UP || code == android.view.KeyEvent.KEYCODE_VOLUME_DOWN)

    override fun onKeyDown(keyCode: Int, event: android.view.KeyEvent): Boolean {
        if (!volume(keyCode)) return super.onKeyDown(keyCode, event)
        if (event.repeatCount == 0) VolumeKeys.handler?.invoke(keyCode == android.view.KeyEvent.KEYCODE_VOLUME_UP)
        return true
    }

    override fun onKeyUp(keyCode: Int, event: android.view.KeyEvent): Boolean =
        volume(keyCode) || super.onKeyUp(keyCode, event)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            LumenTheme {
                Surface(Modifier.fillMaxSize()) { App() }
            }
        }
    }
}

/** Mantém a conexão viva enquanto o app está aberto (inclusive ao girar a tela). */
class AppModel(app: Application) : AndroidViewModel(app) {
    private val _client = MutableStateFlow<LumenClient?>(null)
    val client: StateFlow<LumenClient?> = _client

    init {
        // Abre direto no último computador usado.
        Saved.load(app)?.let { connect(it) }
    }

    private var search: Job? = null

    fun connect(h: Host) {
        Saved.save(getApplication(), h)
        open(h)
    }

    /** Abre a conexão. [token]: autorização que já valia no mesmo computador, no IP antigo. */
    private fun open(h: Host, token: String? = null) {
        _client.value?.close()
        val app = getApplication<Application>()
        val c = LumenClient(
            h,
            tokens = { (listOfNotNull(token) + Saved.tokens(app, it)).distinct() },
            onAuthorized = { computer, t -> Saved.authorized(app, computer, t) },
            lastRole = Saved.role(app),
            onRole = { Saved.setRole(app, it) },
        )
        _client.value = c
        c.connect()
        search?.cancel()
        search = viewModelScope.launch { follow(c) }
    }

    /**
     * O computador parou de responder: pode estar em outro IP (outra rede, roteador reiniciado).
     * Procura o mesmo na rede e troca só o endereço; a autorização continua valendo.
     */
    private suspend fun follow(c: LumenClient) {
        combine(c.status, c.paused) { s, paused -> s != LumenClient.Status.Online && !paused }
            .distinctUntilChanged()
            .collectLatest { lost ->
                // Uma queda rápida volta sozinha no mesmo endereço.
                if (lost) delay(2000)
                while (lost) {
                    // A busca do Android às vezes trava: começa outra de tempos em tempos.
                    val h = withTimeoutOrNull(20_000) {
                        discoverLumen(getApplication())
                            .mapNotNull { l -> l.firstOrNull { sameComputer(c.computer, it) && (it.address != c.host.address || it.port != c.host.port) } }
                            .catch { }
                            .firstOrNull()
                    }
                    // Confirma que ele responde ali antes de largar o endereço antigo.
                    val found = h?.let { c.whoIs(it) }
                    if (found != null && sameComputer(c.computer, found)) {
                        open(found, c.token)
                        return@collectLatest
                    }
                    delay(3000)
                }
            }
    }

    fun disconnect() {
        search?.cancel()
        _client.value?.close()
        _client.value = null
        Saved.forget(getApplication())
    }

    override fun onCleared() {
        _client.value?.close()
    }
}

@Composable
fun App(vm: AppModel = viewModel()) {
    val ctx = LocalContext.current
    val client by vm.client.collectAsStateWithLifecycle()
    // Câmera ou tela: escolhido em Mais, fica até a pessoa sair pelo botão da própria tela, mesmo
    // fechando o app (pedido do usuário).
    var chosen by remember { mutableStateOf(Saved.mode(ctx)) }
    val choose = { m: Mode ->
        chosen = m
        Saved.setMode(ctx, m)
    }
    val c = client
    // Conexão nova (o computador mudou de IP): a tela recomeça com ela.
    key(c) {
        if (c == null) ConnectScreen(onConnect = vm::connect)
        else Connected(c, chosen, choose, onDisconnect = vm::disconnect)
    }
}

/** O app ligado a um computador: a função do aparelho diz o que aparece, e muda na hora. */
@Composable
private fun Connected(client: LumenClient, chosen: Mode, choose: (Mode) -> Unit, onDisconnect: () -> Unit) {
    val role by client.role.collectAsStateWithLifecycle()
    val needsPin by client.needsPin.collectAsStateWithLifecycle()
    val access = accessOf(role)
    val mode = modeFor(access, chosen)
    LaunchedEffect(role, chosen) { if (role != null && !keepsMode(access, chosen)) choose(Mode.Control) }

    // Em segundo plano o app desconecta (menos como tela ou câmera, que seguem trabalhando).
    val owner = LocalLifecycleOwner.current
    // Com um vídeo deste celular no telão, também: é por aqui que o app sabe que ele acabou.
    val video by PhoneVideo.current.collectAsStateWithLifecycle()
    val working = !needsPin && (mode != Mode.Control || video != null)
    DisposableEffect(owner, working) {
        val obs = LifecycleEventObserver { _, e ->
            when (e) {
                Lifecycle.Event.ON_STOP -> if (!working) client.pauseSoon()
                Lifecycle.Event.ON_START -> client.resume()
                else -> {}
            }
        }
        owner.lifecycle.addObserver(obs)
        onDispose { owner.lifecycle.removeObserver(obs) }
    }
    when {
        needsPin -> Box(Modifier.fillMaxSize().safeDrawingPadding()) {
            PairScreen(client, onDisconnect) { camera -> choose(if (camera) Mode.Camera else Mode.Control) }
        }
        mode == Mode.Camera -> CameraMode(client, locked = access == Access.Camera, onExit = { choose(Mode.Control) }, onDisconnect)
        mode == Mode.Screen -> OwnScreen(client, access, onExit = { choose(Mode.Control) }, onDisconnect)
        else -> ControlScreen(client, access, onDisconnect, onUse = choose)
    }
}
