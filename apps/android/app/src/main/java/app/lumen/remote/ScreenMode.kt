package app.lumen.remote

import android.annotation.SuppressLint
import android.app.Activity
import android.content.pm.ActivityInfo
import android.graphics.Color
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

/**
 * O celular vira uma tela do Lumen: abre a mesma página que as TVs usam
 * (http://<computador>:7070/#/output/<id>), em tela cheia e sem apagar.
 * O botão voltar volta para o controle.
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun ScreenMode(client: LumenClient, outputId: String, onExit: () -> Unit) {
    val activity = LocalContext.current as Activity
    BackHandler(onBack = onExit)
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
    AndroidView(
        modifier = Modifier.fillMaxSize(),
        factory = { ctx ->
            WebView(ctx).apply {
                setBackgroundColor(Color.BLACK)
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
}
