package app.lumen.remote

import android.Manifest
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.put
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonArray
import androidx.compose.runtime.rememberUpdatedState
import androidx.camera.core.SurfaceOrientedMeteringPointFactory
import androidx.camera.core.FocusMeteringAction
import android.view.WindowManager
import androidx.camera.camera2.interop.ExperimentalCamera2Interop
import androidx.camera.camera2.interop.Camera2Interop
import androidx.annotation.OptIn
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
import androidx.compose.runtime.mutableIntStateOf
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

@OptIn(ExperimentalCamera2Interop::class)
@androidx.annotation.RequiresApi(28)
private fun usePhysical(view: Preview.Builder, analysis: ImageAnalysis.Builder, id: String) {
    Camera2Interop.Extender(view).setPhysicalCameraId(id)
    Camera2Interop.Extender(analysis).setPhysicalCameraId(id)
}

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
    /** As câmeras que o aparelho libera, e a escolhida. */
    var available by remember { mutableStateOf(listOf<Lens>()) }
    var lensId by rememberSaveable { mutableStateOf("") }
    var fpsLimit by rememberSaveable { mutableIntStateOf(0) }
    var paused by rememberSaveable { mutableStateOf(false) }
    var dark by rememberSaveable { mutableStateOf(false) }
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
    var analysisUse by remember { mutableStateOf<ImageAnalysis?>(null) }
    // Outra câmera (ou outra qualidade) começa sem nada ligado.
    val settings = remember(camera) { LensSettings(camera?.cameraInfo?.zoomState?.value?.zoomRatio ?: 1f) }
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

    DisposableEffect(lensId, quality, orientation) {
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
            available = lenses(ctx, p)
            val lens = available.firstOrNull { it.id == lensId } ?: available.firstOrNull()
            val viewBuilder = Preview.Builder().setTargetRotation(rotation)
            val analysisBuilder = ImageAnalysis.Builder()
                .setResolutionSelector(selector)
                .setTargetRotation(rotation)
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
            if (lens?.physical != null && Build.VERSION.SDK_INT >= 28) {
                usePhysical(viewBuilder, analysisBuilder, lens.physical)
            }
            val view = viewBuilder.build().also { it.setSurfaceProvider(preview.surfaceProvider) }
            val analysis = analysisBuilder.build().also { it.setAnalyzer(executor, stream) }
            runCatching {
                p.unbindAll()
                camera = p.bindToLifecycle(owner, lens?.selector() ?: CameraSelector.DEFAULT_BACK_CAMERA, view, analysis)
                analysisUse = analysis
            }.onFailure {
                client.reportError("Não consegui abrir a câmera: ${it.message}")
                // Volta à principal.
                if (lensId.isNotEmpty()) lensId = ""
            }
        }, ContextCompat.getMainExecutor(ctx))
        onDispose { camera = null; analysisUse = null; provider?.unbindAll() }
    }

    camera?.let { ApplyLens(it, settings) }
    val lens = available.firstOrNull { it.id == lensId } ?: available.firstOrNull()
    val nextLens = {
        if (available.size > 1) lensId = available[(available.indexOf(lens) + 1) % available.size].id
    }
    stream.fpsLimit = fpsLimit
    stream.paused = paused

    /** Conta ao computador como está; ele mostra no painel do celular. */
    fun report() {
        val cam = camera
        val zoom = cam?.zoomRange()
        val exposure = cam?.cameraInfo?.exposureState
        val health = phoneHealth(ctx)
        stream.report(
            buildJsonObject {
                putJsonArray("lenses") {
                    available.forEach { l -> addJsonObject { put("id", l.id); put("label", l.label) } }
                }
                put("lens", lens?.id ?: "")
                put("zoom", settings.zoom)
                put("zoom_min", zoom?.start ?: 1f)
                put("zoom_max", zoom?.endInclusive ?: 1f)
                put("has_torch", cam?.cameraInfo?.hasFlashUnit() == true)
                put("torch", settings.torch)
                put("focus_locked", settings.locked)
                put("exposure", settings.exposure)
                put("exposure_min", if (exposure?.isExposureCompensationSupported == true) exposure.exposureCompensationRange.lower else 0)
                put("exposure_max", if (exposure?.isExposureCompensationSupported == true) exposure.exposureCompensationRange.upper else 0)
                put("white", settings.white)
                put("quality", quality.name.lowercase())
                put("fps_limit", fpsLimit)
                put("fps", fps)
                put("kbps", stream.kbps)
                put("weak", weak != CameraStream.Weak.No)
                health.battery?.let { put("battery", it) }
                put("charging", health.charging)
                health.temp?.let { put("temp", it) }
                health.signal?.let { put("signal", it) }
                put("path", stream.path)
                put("paused", paused)
                put("dark", dark)
            },
        )
    }

    // De dois em dois segundos, e logo depois de cada ordem.
    var tick by remember { mutableIntStateOf(0) }
    val latestReport by rememberUpdatedState(::report)
    LaunchedEffect(tick) {
        delay(300)
        while (true) {
            latestReport()
            delay(2000)
        }
    }

    val obey by rememberUpdatedState { order: JsonObject ->
        fun bool(k: String) = order[k]?.jsonPrimitive?.booleanOrNull
        fun text(k: String) = order[k]?.jsonPrimitive?.contentOrNull
        text("lens")?.let { id -> if (available.any { it.id == id }) lensId = id }
        order["zoom"]?.jsonPrimitive?.floatOrNull?.let { settings.zoom = it }
        bool("torch")?.let { settings.torch = it }
        bool("focus_lock")?.let { settings.locked = it }
        order["exposure"]?.jsonPrimitive?.intOrNull?.let { settings.exposure = it }
        text("white")?.let { settings.white = it }
        text("quality")?.let { name -> Quality.entries.firstOrNull { it.name.lowercase() == name }?.let { quality = it } }
        order["fps_limit"]?.jsonPrimitive?.intOrNull?.let { fpsLimit = it.coerceIn(0, 60) }
        bool("paused")?.let { paused = it }
        bool("dark")?.let { dark = it }
        (order["focus"] as? JsonArray)?.let { at ->
            val x = at.getOrNull(0)?.jsonPrimitive?.floatOrNull
            val y = at.getOrNull(1)?.jsonPrimitive?.floatOrNull
            val cam = camera
            val use = analysisUse
            if (x != null && y != null && cam != null && use != null) {
                val (sx, sy) = sensorPoint(x.coerceIn(0f, 1f), y.coerceIn(0f, 1f), stream.rotation)
                settings.locked = false
                val point = SurfaceOrientedMeteringPointFactory(1f, 1f, use).createPoint(sx, sy)
                runCatching { cam.cameraControl.startFocusAndMetering(FocusMeteringAction.Builder(point).build()) }
            }
        }
        tick++
    }
    LaunchedEffect(stream) { stream.orders.collect { obey(it) } }

    // Tela preta e brilho no mínimo: a câmera continua filmando.
    DisposableEffect(dark) {
        val window = (ctx as? Activity)?.window
        fun brightness(value: Float) {
            window?.let { w -> w.attributes = w.attributes.apply { screenBrightness = value } }
        }
        if (dark) brightness(0.01f)
        onDispose { if (dark) brightness(WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE) }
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
            IconButton(onClick = nextLens, Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)) {
                Icon(Icons.Filled.Cameraswitch, "Trocar câmera", tint = Color.White)
            }
        }

        camera?.let { CameraControls(it, settings, Modifier.align(Alignment.CenterEnd).safeDrawingPadding().padding(end = 12.dp)) }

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
                problem ?: if (paused) "Pausada pelo computador" else if (onAir) "Borda vermelha = sua câmera está no ar" else "O operador põe a câmera no telão pelo computador",
                color = if (problem != null) C.warn else Color.White.copy(alpha = 0.75f), fontSize = 12.sp,
            )
            if (paused) Button(onClick = { paused = false; tick++ }) { Text("Continuar filmando") }
        }
        // Tela apagada pelo computador: um toque acende.
        if (dark) Box(Modifier.fillMaxSize().background(Color.Black).clickable { dark = false; tick++ })
    }
}
