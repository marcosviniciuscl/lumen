package app.lumen.remote

import android.Manifest
import android.app.Activity
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.os.Build
import android.util.Size
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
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
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Cameraswitch
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.LinkOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import java.util.concurrent.Executors

/** Qualidade da transmissão: em H.264 (quadros/s e bits por segundo) e no jeito antigo, em JPEG. */
enum class Quality(val label: String, val size: Size, val fps: Int, val bitrate: Int, val jpegFps: Int, val jpeg: Int) {
    /** Padrão: a taxa muda sozinha conforme a rede ([AutoRate]). */
    Auto("Auto", Size(1280, 720), 30, 4_000_000, 15, 70),
    Low("Leve", Size(854, 480), 24, 1_500_000, 12, 60),
    Mid("Normal", Size(1280, 720), 30, 4_000_000, 15, 70),
    High("Alta", Size(1920, 1080), 30, 8_000_000, 15, 75),
}

/**
 * O celular vira uma câmera do Lumen: transmite pelo Wi-Fi e o operador põe
 * no telão. A tela fica deitada (a imagem do telão é deitada) e não tem botão
 * de projetar: quem filma não mexe no que o operador está fazendo; só vê se a
 * câmera está no ar (selo e borda vermelha, prancha 11k). Funciona melhor num tripé.
 *
 * O botão voltar não sai daqui: só o botão da tela, que confirma. [locked] (função "Só câmera"): não
 * há para onde sair; dá só para trocar de computador.
 */
@Composable
fun CameraMode(client: LumenClient, locked: Boolean, onExit: () -> Unit, onDisconnect: () -> Unit) {
    val ctx = LocalContext.current
    var leaving by remember { mutableStateOf(false) }
    val leave = { leaving = true }
    BackHandler(onBack = leave)
    // Deitada enquanto a câmera está aberta; ao sair, volta como estava.
    DisposableEffect(Unit) {
        val activity = ctx as? Activity
        val old = activity?.requestedOrientation
        activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        onDispose { if (activity != null && old != null) activity.requestedOrientation = old }
    }
    var granted by remember {
        mutableStateOf(ContextCompat.checkSelfPermission(ctx, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED)
    }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted = it }
    LaunchedEffect(Unit) { if (!granted) ask.launch(Manifest.permission.CAMERA) }

    Box(Modifier.fillMaxSize().background(Color.Black)) {
        if (granted) {
            CameraLive(client, locked, leave)
        } else {
            Column(
                Modifier.align(Alignment.Center).padding(32.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("Para transmitir, o Lumen precisa usar a câmera.", color = Color.White, fontSize = 17.sp)
                Button(onClick = { ask.launch(Manifest.permission.CAMERA) }) { Text("Permitir a câmera") }
                OutlinedButton(onClick = leave) { Text(if (locked) "Trocar de computador" else "Sair da câmera") }
            }
        }
    }
    if (leaving) {
        val camId = remember { Saved.cameraId(ctx) }
        val onAir = client.state.collectAsStateWithLifecycle().value?.cameraOnAir(camId) == true
        AlertDialog(
            onDismissRequest = { leaving = false },
            title = { Text(if (locked) "Trocar de computador?" else "Sair da câmera?") },
            text = {
                Text(
                    when {
                        onAir -> "Sua câmera está no telão agora. Se você sair, ela some de lá."
                        locked -> "Este celular está como Só câmera. Quem muda isso é o computador, em Configurações › Controle remoto."
                        else -> "O celular volta a ser controle."
                    },
                )
            },
            confirmButton = {
                TextButton(onClick = { leaving = false; if (locked) onDisconnect() else onExit() }) { Text(if (locked) "Trocar" else "Sair") }
            },
            dismissButton = { TextButton(onClick = { leaving = false }) { Text("Continuar filmando") } },
        )
    }
}

@Composable
private fun CameraLive(client: LumenClient, locked: Boolean, onLeave: () -> Unit) {
    val ctx = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val state by client.state.collectAsStateWithLifecycle()
    var back by rememberSaveable { mutableStateOf(true) }
    var quality by rememberSaveable { mutableStateOf(Quality.Auto) }
    val camId = remember { Saved.cameraId(ctx) }
    val stream = remember { CameraStream(ctx.applicationContext, client, camId, Build.MODEL ?: "Celular") }
    val status by stream.status.collectAsStateWithLifecycle()
    val fps by stream.fps.collectAsStateWithLifecycle()
    val cable by stream.cable.collectAsStateWithLifecycle()
    val weak by stream.weak.collectAsStateWithLifecycle()
    val preview = remember { PreviewView(ctx).apply { keepScreenOn = true } }
    /** A câmera aberta, para o flash, o zoom e a trava. */
    var camera by remember { mutableStateOf<androidx.camera.core.Camera?>(null) }
    val executor = remember { Executors.newSingleThreadExecutor() }
    // Girar o celular muda a orientação da imagem que sai.
    val orientation = LocalConfiguration.current.orientation

    DisposableEffect(Unit) {
        stream.start()
        onDispose {
            // Saiu da câmera: tira do telão se ela estava no ar (quem não projeta não manda: o
            // computador tira sozinho quando a imagem para).
            if (client.state.value?.liveCamera == camId && accessOf(client.role.value) == Access.Full) client.send(cmd("hide_camera"))
            stream.stop()
            executor.shutdown()
        }
    }

    DisposableEffect(back, quality, orientation) {
        stream.quality = quality
        val future = ProcessCameraProvider.getInstance(ctx)
        var provider: ProcessCameraProvider? = null
        future.addListener({
            val p = future.get()
            provider = p
            val rotation = preview.display?.rotation ?: android.view.Surface.ROTATION_0
            val selector = ResolutionSelector.Builder()
                .setResolutionStrategy(ResolutionStrategy(quality.size, ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER))
                .build()
            val view = Preview.Builder().setTargetRotation(rotation).build().also { it.setSurfaceProvider(preview.surfaceProvider) }
            val analysis = ImageAnalysis.Builder()
                .setResolutionSelector(selector)
                .setTargetRotation(rotation)
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
                .build()
                .also { it.setAnalyzer(executor, stream) }
            val cam = if (back) CameraSelector.DEFAULT_BACK_CAMERA else CameraSelector.DEFAULT_FRONT_CAMERA
            runCatching {
                p.unbindAll()
                camera = p.bindToLifecycle(owner, cam, view, analysis)
            }.onFailure { client.reportError("Não consegui abrir a câmera: ${it.message}") }
        }, ContextCompat.getMainExecutor(ctx))
        onDispose { camera = null; provider?.unbindAll() }
    }

    val onAir = state?.cameraOnAir(camId) == true
    // Aqui não há a barra de avisos do controle: o problema aparece embaixo por uns segundos.
    val problem by client.errors.collectAsStateWithLifecycle()
    LaunchedEffect(problem) {
        if (problem != null) {
            delay(6000)
            client.clearError()
        }
    }

    Box(Modifier.fillMaxSize()) {
        AndroidView({ preview }, Modifier.fillMaxSize())
        // Borda vermelha = a câmera está no ar (prancha 11k).
        if (onAir) Box(Modifier.fillMaxSize().border(5.dp, C.live))

        Row(
            Modifier.fillMaxWidth().safeDrawingPadding().padding(8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val (dot, label) = when {
                onAir -> C.live to "NO TELÃO"
                status == CameraStream.Status.Live -> C.ok to "Transmitindo ${if (cable) "pelo cabo" else "pelo Wi-Fi"} · $fps qps"
                status == CameraStream.Status.Denied -> C.live to "Celular não autorizado"
                status == CameraStream.Status.Offline -> C.warn to "Sem conexão · tentando de novo"
                else -> C.warn to "Conectando…"
            }
            Row(
                Modifier.background(Color.Black.copy(alpha = 0.55f), RoundedCornerShape(20.dp)).padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(Modifier.size(9.dp).background(dot, CircleShape))
                Text(label, color = Color.White, fontSize = 13.sp, fontWeight = if (onAir) FontWeight.Bold else FontWeight.Normal)
            }
            Box(Modifier.weight(1f))
            if (locked) {
                IconButton(onClick = onLeave, Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)) {
                    Icon(Icons.Filled.LinkOff, "Trocar de computador", tint = Color.White)
                }
            } else {
                Row(
                    Modifier.height(44.dp).clip(RoundedCornerShape(22.dp)).background(Color.Black.copy(alpha = 0.45f)).clickable(onClick = onLeave)
                        .padding(horizontal = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.Filled.Close, null, tint = Color.White, modifier = Modifier.size(18.dp))
                    Text("Sair da câmera", color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                }
            }
            IconButton(onClick = { back = !back }, Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)) {
                Icon(Icons.Filled.Cameraswitch, "Trocar câmera", tint = Color.White)
            }
        }

        camera?.let { CameraControls(it, Modifier.align(Alignment.CenterEnd).safeDrawingPadding().padding(end = 12.dp)) }

        Column(
            Modifier.align(Alignment.BottomCenter).fillMaxWidth().safeDrawingPadding().padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // Só câmera nunca passa pelo controle, onde aparece a versão nova do app.
            if (locked && !onAir) Box(Modifier.widthIn(max = 460.dp)) { UpdateBanner(client) }
            if (weak != CameraStream.Weak.No && status == CameraStream.Status.Live) {
                Row(
                    Modifier.background(Color.Black.copy(alpha = 0.7f), RoundedCornerShape(12.dp)).padding(horizontal = 14.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    val text = when {
                        quality != Quality.Auto -> "Rede fraca para a qualidade ${quality.label}"
                        weak == CameraStream.Weak.Yes -> "Rede fraca: baixando a qualidade"
                        cable -> "O cabo não está dando conta"
                        else -> "Rede muito fraca: ligue o cabo USB ou chegue perto do roteador"
                    }
                    Text(text, color = C.warn, fontSize = 13.sp, modifier = Modifier.padding(vertical = 8.dp))
                    if (quality != Quality.Auto) TextButton(onClick = { quality = Quality.Auto }) { Text("Usar Auto") }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Quality.entries.forEach { q ->
                    FilterChip(
                        selected = quality == q, onClick = { quality = q },
                        label = { Text(q.label, color = Color.White, fontSize = 12.sp) },
                    )
                }
            }
            Text(
                problem ?: if (onAir) "Borda vermelha = sua câmera está no ar" else "O operador põe a câmera no telão pelo computador",
                color = if (problem != null) C.warn else Color.White.copy(alpha = 0.75f), fontSize = 12.sp,
            )
        }
    }
}
