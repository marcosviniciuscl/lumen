package app.lumen.remote

import android.app.Application
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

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

    fun connect(h: Host) {
        _client.value?.close()
        Saved.save(getApplication(), h)
        val app = getApplication<Application>()
        _client.value = LumenClient(h, Saved.token(app, h)) { Saved.saveToken(app, h, it) }.also { it.connect() }
    }

    fun disconnect() {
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
    val client by vm.client.collectAsStateWithLifecycle()
    // Tela escolhida para "usar o celular como tela" (id da saída).
    var screen by rememberSaveable { mutableStateOf<String?>(null) }
    var camera by rememberSaveable { mutableStateOf(false) }
    val c = client
    // Em segundo plano o app desconecta (menos como tela ou câmera, que seguem trabalhando).
    val owner = LocalLifecycleOwner.current
    val working = screen != null || camera
    DisposableEffect(c, owner, working) {
        val obs = LifecycleEventObserver { _, e ->
            when (e) {
                Lifecycle.Event.ON_STOP -> if (!working) c?.pauseSoon()
                Lifecycle.Event.ON_START -> c?.resume()
                else -> {}
            }
        }
        owner.lifecycle.addObserver(obs)
        onDispose { owner.lifecycle.removeObserver(obs) }
    }
    when {
        c == null -> ConnectScreen(onConnect = vm::connect)
        screen != null -> ScreenMode(c, screen!!, onExit = { screen = null })
        camera -> CameraMode(c, onExit = { camera = false })
        else -> ControlScreen(c, onDisconnect = vm::disconnect, onUseAsScreen = { screen = it }, onCamera = { camera = true })
    }
}
