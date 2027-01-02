package app.lumen.remote

import android.hardware.camera2.CaptureRequest
import androidx.annotation.OptIn
import androidx.camera.camera2.interop.Camera2CameraControl
import androidx.camera.camera2.interop.CaptureRequestOptions
import androidx.camera.camera2.interop.ExperimentalCamera2Interop
import androidx.camera.core.Camera
import androidx.camera.core.FocusMeteringAction
import androidx.camera.core.SurfaceOrientedMeteringPointFactory
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.FlashOff
import androidx.compose.material.icons.filled.FlashOn
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.LockOpen
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.util.Locale

/** Flash aceso, zoom e "travar imagem" (foco, brilho e cor param de mudar sozinhos). */
@Composable
fun CameraControls(camera: Camera, modifier: Modifier = Modifier) {
    val zoomState = camera.cameraInfo.zoomState.value
    val min = zoomState?.minZoomRatio ?: 1f
    // Além disso a imagem vira borrão.
    val max = minOf(zoomState?.maxZoomRatio ?: 1f, 8f)
    // Outra câmera (frente/trás, outra qualidade) começa sem nada ligado.
    var torch by remember(camera) { mutableStateOf(false) }
    var locked by remember(camera) { mutableStateOf(false) }
    var zoom by remember(camera) { mutableFloatStateOf(zoomState?.zoomRatio ?: 1f) }
    LaunchedEffect(camera, torch) { camera.cameraControl.enableTorch(torch) }
    LaunchedEffect(camera, locked) { lockPicture(camera, locked) }

    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val round = Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)
        if (camera.cameraInfo.hasFlashUnit()) {
            IconButton(onClick = { torch = !torch }, round) {
                Icon(if (torch) Icons.Filled.FlashOn else Icons.Filled.FlashOff, if (torch) "Apagar o flash" else "Acender o flash", tint = if (torch) C.warn else Color.White)
            }
        }
        IconButton(onClick = { locked = !locked }, round) {
            Icon(if (locked) Icons.Filled.Lock else Icons.Filled.LockOpen, if (locked) "Soltar foco e brilho" else "Travar foco e brilho", tint = if (locked) C.warn else Color.White)
        }
        if (max > min) {
            Column(
                Modifier.width(150.dp).background(Color.Black.copy(alpha = 0.45f), RoundedCornerShape(16.dp)).padding(horizontal = 10.dp, vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("Zoom ${String.format(Locale("pt", "BR"), "%.1f", zoom)}×", color = Color.White, fontSize = 12.sp)
                Slider(value = zoom, onValueChange = { zoom = it; camera.cameraControl.setZoomRatio(it) }, valueRange = min..max)
            }
        }
    }
}

/** Trava (ou solta) o foco no meio da imagem, o brilho e a cor. */
@OptIn(ExperimentalCamera2Interop::class)
private fun lockPicture(camera: Camera, lock: Boolean) {
    val control = camera.cameraControl
    if (lock) {
        val center = SurfaceOrientedMeteringPointFactory(1f, 1f).createPoint(0.5f, 0.5f)
        // Foca no meio uma vez e fica (sem voltar ao foco automático).
        runCatching { control.startFocusAndMetering(FocusMeteringAction.Builder(center, FocusMeteringAction.FLAG_AF).disableAutoCancel().build()) }
    } else {
        control.cancelFocusAndMetering()
    }
    Camera2CameraControl.from(control).captureRequestOptions = CaptureRequestOptions.Builder()
        .setCaptureRequestOption(CaptureRequest.CONTROL_AE_LOCK, lock)
        .setCaptureRequestOption(CaptureRequest.CONTROL_AWB_LOCK, lock)
        .build()
}
