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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.util.Locale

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

/** Flash aceso, zoom e "travar imagem" (foco, brilho e cor param de mudar sozinhos). */
@Composable
internal fun CameraControls(ui: CameraUi, change: ((CameraUi) -> CameraUi) -> Unit, modifier: Modifier = Modifier) {
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val round = Modifier.background(Color.Black.copy(alpha = 0.45f), CircleShape)
        if (ui.hasTorch) {
            IconButton(onClick = { change { it.copy(torch = !it.torch) } }, round) {
                Icon(if (ui.torch) Icons.Filled.FlashOn else Icons.Filled.FlashOff, if (ui.torch) "Apagar o flash" else "Acender o flash", tint = if (ui.torch) C.warn else Color.White)
            }
        }
        IconButton(onClick = { change { it.copy(focusLocked = !it.focusLocked) } }, round) {
            Icon(if (ui.focusLocked) Icons.Filled.Lock else Icons.Filled.LockOpen, if (ui.focusLocked) "Soltar foco e brilho" else "Travar foco e brilho", tint = if (ui.focusLocked) C.warn else Color.White)
        }
        if (ui.zoomMax > ui.zoomMin) {
            Column(
                Modifier.width(150.dp).background(Color.Black.copy(alpha = 0.45f), RoundedCornerShape(16.dp)).padding(horizontal = 10.dp, vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("Zoom ${String.format(Locale("pt", "BR"), "%.1f", ui.zoom)}×", color = Color.White, fontSize = 12.sp)
                Slider(value = ui.zoom.coerceIn(ui.zoomMin, ui.zoomMax), onValueChange = { z -> change { it.copy(zoom = z) } }, valueRange = ui.zoomMin..ui.zoomMax)
            }
        }
    }
}

/** Trava (ou solta) o foco no meio da imagem, o brilho e a cor. */
@OptIn(ExperimentalCamera2Interop::class)
internal fun lockPicture(camera: Camera, lock: Boolean, white: String) {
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
