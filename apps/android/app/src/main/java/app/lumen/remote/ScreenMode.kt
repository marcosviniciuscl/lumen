package app.lumen.remote

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.pm.ActivityInfo
import android.os.Build
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.DesktopWindows
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.webrtc.RendererCommon
import org.webrtc.SurfaceViewRenderer

/**
 * O celular como tela (prancha 11g): pede a tela dele ao computador e mostra. Fica assim até a
 * pessoa sair pelo botão da tela, mesmo fechando o app. Com a função "Só tela" não há para onde
 * sair: o botão abre só as opções da tela.
 */
@Composable
fun OwnScreen(client: LumenClient, access: Access, onExit: () -> Unit, onDisconnect: () -> Unit) {
    val ctx = LocalContext.current
    val locked = access == Access.Screen
    val status by client.status.collectAsStateWithLifecycle()
    var id by rememberSaveable { mutableStateOf<String?>(null) }
    var setup by rememberSaveable { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    LaunchedEffect(status, attempt) {
        if (id != null || status != LumenClient.Status.Online) return@LaunchedEffect
        error = null
        try {
            // "Só tela" sem escolha ainda: igual ao telão.
            id = client.registerScreen(ctx, if (locked) ScreenPrefs.role(ctx, "presentation") else ScreenPrefs.role(ctx))
        } catch (e: LumenException) {
            error = e.message
        }
    }
    val screen = id
    when {
        setup -> Column(Modifier.fillMaxSize().safeDrawingPadding()) {
            UpdateBanner(client)
            ScreenSetup(client, access, onBack = { setup = false }, onStart = { id = it; setup = false }, onDisconnect = onDisconnect)
        }
        screen != null -> key(screen) {
            ScreenMode(client, screen, if (locked) "Opções da tela" else "Sair do modo tela") { if (locked) setup = true else onExit() }
        }
        else -> Column(
            Modifier.fillMaxSize().safeDrawingPadding().padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterVertically),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            BackHandler {}
            val e = error
            if (e == null) Waiting(client, onDisconnect)
            else {
                Text(e, color = C.warn, textAlign = TextAlign.Center)
                FlatButton("Tentar de novo", primary = true) { attempt++ }
                if (locked) TextButton(onClick = onDisconnect) { Text("Escolher outro computador") }
            }
            if (!locked) TextButton(onClick = onExit) { Text("Sair do modo tela") }
        }
    }
}

/**
 * Cria a tela deste aparelho em "Telas e saídas" do computador (ou acha a de antes) e devolve o id.
 * Computador antigo, sem isso: usa uma tela que já exista com a mesma função.
 */
suspend fun LumenClient.registerScreen(ctx: Context, role: String): String {
    val params = buildJsonObject {
        put("id", ScreenPrefs.screenId(ctx))
        put("role", role)
        put("name", Build.MODEL ?: "Celular")
    }
    return try {
        request("register_screen", params).jsonObject["id"]?.jsonPrimitive?.content
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        if (!e.message.orEmpty().contains("desconhecida")) throw LumenException(e.message ?: "Não deu para falar com o computador.")
        outputs.value.filter { it.role == role }.sortedByDescending { it.network }.firstOrNull()?.id
            ?: throw LumenException("Atualize o Lumen do computador, ou crie esta tela lá em Telas e saídas.")
    } ?: throw LumenException("Não deu para falar com o computador.")
}

/**
 * A tela em si, cheia e sem apagar: a Apresentação recebe o telão em vídeo ([ScreenStream]); os
 * retornos abrem a mesma página que as TVs usam. Tocar nela (ou apertar voltar) mostra o botão
 * [button] por uns segundos.
 */
@Composable
private fun ScreenMode(client: LumenClient, outputId: String, button: String, onButton: () -> Unit) {
    val activity = LocalContext.current as Activity
    var touches by remember { mutableIntStateOf(0) }
    var visible by remember { mutableStateOf(true) }
    val focus = remember { FocusRequester() }
    BackHandler { touches++ }
    LaunchedEffect(touches) {
        visible = true
        // TV Box: o controle remoto já fica no botão.
        withFrameNanos {}
        runCatching { focus.requestFocus() }
        delay(4000)
        visible = false
    }
    val keepOn = ScreenPrefs.keepOn(activity)
    DisposableEffect(Unit) {
        val ctl = WindowCompat.getInsetsController(activity.window, activity.window.decorView)
        val full = ScreenPrefs.landscape(activity)
        val bright = ScreenPrefs.bright(activity)
        val oldOrientation = activity.requestedOrientation
        val oldBrightness = activity.window.attributes.screenBrightness
        if (full) {
            ctl.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            ctl.hide(WindowInsetsCompat.Type.systemBars())
            activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        }
        if (bright) activity.window.attributes = activity.window.attributes.apply { screenBrightness = 1f }
        onDispose {
            ctl.show(WindowInsetsCompat.Type.systemBars())
            activity.requestedOrientation = oldOrientation
            activity.window.attributes = activity.window.attributes.apply { screenBrightness = oldBrightness }
        }
    }
    val view = LocalView.current
    DisposableEffect(view, keepOn) {
        view.keepScreenOn = keepOn
        onDispose { view.keepScreenOn = false }
    }
    val outputs by client.outputs.collectAsStateWithLifecycle()
    val stream = remember { ScreenStream(activity.applicationContext, client, outputId) }
    val info by stream.info.collectAsStateWithLifecycle()
    // A função pode mudar no computador com a tela aberta.
    val role = outputs.firstOrNull { it.id == outputId }?.role
    val video = role == "presentation" && info.status != ScreenStream.Status.Page
    // A lista de telas ainda não chegou: espera um pouco antes de abrir a página.
    var waited by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { delay(3000); waited = true }
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        if (video) Video(stream, info) else if (role != null || waited) Page("${client.host.base}/#/output/$outputId")
        // A tela só mostra: os toques são todos daqui.
        Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { touches++ } })
        if (visible) Row(
            Modifier.align(Alignment.TopEnd).safeDrawingPadding().padding(16.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (video && info.status == ScreenStream.Status.Live) Text(
                listOfNotNull(if (info.path == "cable") "Cabo USB" else "Wi-Fi", "${info.height}p".takeIf { info.height > 0 }).joinToString(" · "),
                color = Color.White, fontSize = 14.sp,
                modifier = Modifier.clip(RoundedCornerShape(10.dp)).background(Color.Black.copy(alpha = 0.6f)).padding(12.dp, 8.dp),
            )
            FlatButton(button, Modifier.focusRequester(focus), icon = Icons.Outlined.DesktopWindows) { onButton() }
        }
    }
}

/** O telão em vídeo, inteiro na tela (as sobras ficam pretas). */
@Composable
private fun Video(stream: ScreenStream, info: ScreenStream.Info) {
    val owner = LocalLifecycleOwner.current
    // Fora da frente, para: o computador não desenha à toa.
    DisposableEffect(owner, stream) {
        val watch = LifecycleEventObserver { _, e ->
            if (e == Lifecycle.Event.ON_START) stream.start() else if (e == Lifecycle.Event.ON_STOP) stream.stop()
        }
        owner.lifecycle.addObserver(watch)
        onDispose {
            owner.lifecycle.removeObserver(watch)
            stream.stop()
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        if (info.path == "webrtc") AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                SurfaceViewRenderer(ctx).apply {
                    init(Rtc.egl, null)
                    setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_FIT)
                    stream.renderer(this)
                }
            },
            onRelease = { stream.renderer(null); it.release() },
        ) else AndroidView(
            modifier = Modifier.aspectRatio(16f / 9f),
            factory = { ctx ->
                SurfaceView(ctx).apply {
                    holder.addCallback(object : SurfaceHolder.Callback {
                        override fun surfaceCreated(h: SurfaceHolder) = stream.surface(h.surface)
                        override fun surfaceChanged(h: SurfaceHolder, format: Int, w: Int, height: Int) {}
                        override fun surfaceDestroyed(h: SurfaceHolder) = stream.surface(null)
                    })
                }
            },
        )
        // Uma queda curta não aparece: fica a última imagem.
        var slow by remember { mutableStateOf(false) }
        LaunchedEffect(info.status) {
            slow = false
            if (info.status == ScreenStream.Status.Connecting) { delay(2500); slow = true }
        }
        if (slow) Text(
            "Conectando ao telão…", color = Color.White, fontSize = 16.sp,
            modifier = Modifier.clip(RoundedCornerShape(10.dp)).background(Color.Black.copy(alpha = 0.6f)).padding(14.dp, 10.dp),
        )
    }
}

/** A página da tela, a mesma das TVs. */
@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun Page(url: String) = AndroidView(
    modifier = Modifier.fillMaxSize(),
    factory = { ctx ->
        WebView(ctx).apply {
            setBackgroundColor(android.graphics.Color.BLACK)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            // Vídeo do telão começa sozinho (sem som: o som sai do computador).
            settings.mediaPlaybackRequiresUserGesture = false
            webViewClient = WebViewClient()
            loadUrl(url)
        }
    },
    onRelease = { it.destroy() },
)
