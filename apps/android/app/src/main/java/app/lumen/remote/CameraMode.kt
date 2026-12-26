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
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Cameraswitch
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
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
import java.util.concurrent.Executors

/** Qualidade da transmissão: (rótulo, tamanho, quadros/s, JPEG). */
private enum class Quality(val label: String, val size: Size, val fps: Int, val jpeg: Int) {
    Low("Leve", Size(854, 480), 12, 60),
    Mid("Normal", Size(1280, 720), 15, 70),
    High("Alta", Size(1920, 1080), 15, 75),
}

/**
 * O celular vira uma câmera do Lumen: transmite pelo Wi-Fi e o operador põe
 * no telão. A tela fica deitada (a imagem do telão é deitada) e não tem botão
 * de projetar: quem filma não mexe no que o operador está fazendo; só vê se a
 * câmera está no ar (selo e borda vermelha, prancha 11k). Funciona melhor num tripé.
 */
@Composable
fun CameraMode(client: LumenClient, onExit: () -> Unit) {
    val ctx = LocalContext.current
    BackHandler(onBack = onExit)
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
            CameraLive(client, onExit)
        } else {
            Column(
                Modifier.align(Alignment.Center).padding(32.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("Para transmitir, o Lumen precisa usar a câmera.", color = Color.White, fontSize = 17.sp)
                Button(onClick = { ask.launch(Manifest.permission.CAMERA) }) { Text("Permitir a câmera") }
                OutlinedButton(onClick = onExit) { Text("Voltar") }
            }
        }
    }
}

@Composable
private fun CameraLive(client: LumenClient, onExit: () -> Unit) {
    val ctx = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val state by client.state.collectAsStateWithLifecycle()
    var back by rememberSaveable { mutableStateOf(true) }
    var quality by rememberSaveable { mutableStateOf(Quality.Mid) }
    val camId = remember { Saved.cameraId(ctx) }
    val stream = remember { CameraStream(client, camId, Build.MODEL ?: "Celular") }
    val status by stream.status.collectAsStateWithLifecycle()
    val fps by stream.fps.collectAsStateWithLifecycle()
    val preview = remember { PreviewView(ctx).apply { keepScreenOn = true } }
    val executor = remember { Executors.newSingleThreadExecutor() }
    // Girar o celular muda a orientação da imagem que sai.
    val orientation = LocalConfiguration.current.orientation

    DisposableEffect(Unit) {
        stream.start()
        onDispose {
            // Saiu da câmera: tira do telão se ela estava no ar.
            if (client.state.value?.liveCamera == camId) client.send(cmd("hide_camera"))
            stream.stop()
            executor.shutdown()
        }
    }

    DisposableEffect(back, quality, orientation) {
        stream.maxFps = quality.fps
        stream.quality = quality.jpeg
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
                .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
                .build()
                .also { it.setAnalyzer(executor, stream) }
            val cam = if (back) CameraSelector.DEFAULT_BACK_CAMERA else CameraSelector.DEFAULT_FRONT_CAMERA
            runCatching {
                p.unbindAll()
                p.bindToLifecycle(owner, cam, view, analysis)
            }.onFailure { client.reportError("Não consegui abrir a câmera: ${it.message}") }
        }, ContextCompat.getMainExecutor(ctx))
        onDispose { provider?.unbindAll() }
    }

    val onAir = state?.cameraOnAir(camId) == true

    Box(Modifier.fillMaxSize()) {
        AndroidView({ preview }, Modifier.fillMaxSize())
        // Borda vermelha = a câmera está no ar (prancha 11k).
        if (onAir) Box(Modifier.fillMaxSize().border(5.dp, C.live))

        Row(
            Modifier.fillMaxWidth().safeDrawingPadding().padding(8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            IconButton(onClick = onExit, Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, "Voltar", tint = Color.White)
            }
            val (dot, label) = when {
                onAir -> C.live to "NO TELÃO"
                status == CameraStream.Status.Live -> C.ok to "Transmitindo · $fps qps"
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
            IconButton(onClick = { back = !back }, Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)) {
                Icon(Icons.Filled.Cameraswitch, "Trocar câmera", tint = Color.White)
            }
        }

        Column(
            Modifier.align(Alignment.BottomCenter).fillMaxWidth().safeDrawingPadding().padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Quality.entries.forEach { q ->
                    FilterChip(
                        selected = quality == q, onClick = { quality = q },
                        label = { Text(q.label, color = Color.White, fontSize = 12.sp) },
                    )
                }
            }
            Text(
                if (onAir) "Borda vermelha = sua câmera está no ar" else "O operador põe a câmera no telão pelo computador",
                color = Color.White.copy(alpha = 0.75f), fontSize = 12.sp,
            )
        }
    }
}
