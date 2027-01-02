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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.util.Locale

/** O que está escolhido na câmera aberta: o mesmo aqui e no computador. */
internal class LensSettings(zoom: Float) {
    var torch by mutableStateOf(false)
    var locked by mutableStateOf(false)
    var zoom by mutableFloatStateOf(zoom)
    var exposure by mutableIntStateOf(0)
    var white by mutableStateOf("auto")
}

private val WHITE = mapOf(
    "auto" to CaptureRequest.CONTROL_AWB_MODE_AUTO,
    "incandescent" to CaptureRequest.CONTROL_AWB_MODE_INCANDESCENT,
    "fluorescent" to CaptureRequest.CONTROL_AWB_MODE_FLUORESCENT,
    "daylight" to CaptureRequest.CONTROL_AWB_MODE_DAYLIGHT,
    "cloudy" to CaptureRequest.CONTROL_AWB_MODE_CLOUDY_DAYLIGHT,
)

/** Zoom até onde a imagem ainda presta. */
internal fun Camera.zoomRange(): ClosedFloatingPointRange<Float> {
    val z = cameraInfo.zoomState.value
    val min = z?.minZoomRatio ?: 1f
    return min..maxOf(min, minOf(z?.maxZoomRatio ?: 1f, 8f))
}

/** Leva à câmera o que está em [settings]. */
@Composable
internal fun ApplyLens(camera: Camera, settings: LensSettings) {
    LaunchedEffect(camera, settings.torch) { camera.cameraControl.enableTorch(settings.torch) }
    LaunchedEffect(camera, settings.zoom) {
        val range = camera.zoomRange()
        camera.cameraControl.setZoomRatio(settings.zoom.coerceIn(range.start, range.endInclusive))
    }
    LaunchedEffect(camera, settings.exposure) {
        val range = camera.cameraInfo.exposureState.exposureCompensationRange
        if (camera.cameraInfo.exposureState.isExposureCompensationSupported) {
            camera.cameraControl.setExposureCompensationIndex(settings.exposure.coerceIn(range.lower, range.upper))
        }
    }
    LaunchedEffect(camera, settings.locked, settings.white) { lockPicture(camera, settings.locked, settings.white) }
}

/** Flash aceso, zoom e "travar imagem" (foco, brilho e cor param de mudar sozinhos). */
@Composable
internal fun CameraControls(camera: Camera, settings: LensSettings, modifier: Modifier = Modifier) {
    val range = camera.zoomRange()
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val round = Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)
        if (camera.cameraInfo.hasFlashUnit()) {
            IconButton(onClick = { settings.torch = !settings.torch }, round) {
                Icon(if (settings.torch) Icons.Filled.FlashOn else Icons.Filled.FlashOff, if (settings.torch) "Apagar o flash" else "Acender o flash", tint = if (settings.torch) C.warn else Color.White)
            }
        }
        IconButton(onClick = { settings.locked = !settings.locked }, round) {
            Icon(if (settings.locked) Icons.Filled.Lock else Icons.Filled.LockOpen, if (settings.locked) "Soltar foco e brilho" else "Travar foco e brilho", tint = if (settings.locked) C.warn else Color.White)
        }
        if (range.endInclusive > range.start) {
            Column(
                Modifier.width(150.dp).background(Color.Black.copy(alpha = 0.45f), RoundedCornerShape(16.dp)).padding(horizontal = 10.dp, vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("Zoom ${String.format(Locale("pt", "BR"), "%.1f", settings.zoom)}×", color = Color.White, fontSize = 12.sp)
                Slider(value = settings.zoom.coerceIn(range.start, range.endInclusive), onValueChange = { settings.zoom = it }, valueRange = range)
            }
        }
    }
}

/** Trava (ou solta) o foco no meio da imagem, o brilho e a cor. */
@OptIn(ExperimentalCamera2Interop::class)
private fun lockPicture(camera: Camera, lock: Boolean, white: String) {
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
        .setCaptureRequestOption(CaptureRequest.CONTROL_AWB_MODE, WHITE[white] ?: CaptureRequest.CONTROL_AWB_MODE_AUTO)
        .build()
}
