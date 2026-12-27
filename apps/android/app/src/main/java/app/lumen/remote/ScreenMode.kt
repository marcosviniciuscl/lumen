package app.lumen.remote

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.pm.ActivityInfo
import android.os.Build
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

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
 * A tela em si: abre a mesma página que as TVs usam (http://<computador>:7070/#/output/<id>), em
 * tela cheia e sem apagar. Tocar nela (ou apertar voltar) mostra o botão [button] por uns segundos.
 */
@SuppressLint("SetJavaScriptEnabled")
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
    Box(Modifier.fillMaxSize()) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                WebView(ctx).apply {
                    setBackgroundColor(android.graphics.Color.BLACK)
                    keepScreenOn = keepOn
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    // Vídeo do telão começa sozinho (sem som: o som sai do computador).
                    settings.mediaPlaybackRequiresUserGesture = false
                    webViewClient = WebViewClient()
                    loadUrl("${client.host.base}/#/output/$outputId")
                }
            },
            onRelease = { it.destroy() },
        )
        // A página só mostra: os toques são todos daqui.
        Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { touches++ } })
        if (visible) FlatButton(
            button, Modifier.align(Alignment.TopEnd).safeDrawingPadding().padding(16.dp).focusRequester(focus), icon = Icons.Outlined.DesktopWindows,
        ) { onButton() }
    }
}
