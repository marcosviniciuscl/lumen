package app.lumen.remote

import android.content.Context
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.os.Build
import androidx.annotation.OptIn
import androidx.camera.camera2.interop.Camera2CameraInfo
import androidx.camera.camera2.interop.ExperimentalCamera2Interop
import androidx.camera.core.CameraSelector
import androidx.camera.lifecycle.ProcessCameraProvider

/**
 * Uma câmera que o celular deixa usar. [physical]: uma lente específica de uma câmera que junta
 * várias (a aberta e a de perto, por exemplo).
 */
internal data class Lens(val id: String, val label: String, val camera: String, val physical: String?, val front: Boolean)

/** Todas as câmeras e lentes que o aparelho libera: as de trás primeiro. */
@OptIn(ExperimentalCamera2Interop::class)
internal fun lenses(context: Context, provider: ProcessCameraProvider): List<Lens> {
    val manager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
    val found = mutableListOf<Triple<String, String?, CameraCharacteristics>>()
    for (info in provider.availableCameraInfos) {
        val id = runCatching { Camera2CameraInfo.from(info).cameraId }.getOrNull() ?: continue
        val c = runCatching { manager.getCameraCharacteristics(id) }.getOrNull() ?: continue
        found += Triple(id, null, c)
        if (Build.VERSION.SDK_INT >= 28) {
            val parts = c.physicalCameraIds
            if (parts.size > 1) {
                for (p in parts) runCatching { manager.getCameraCharacteristics(p) }.getOrNull()?.let { found += Triple(id, p, it) }
            }
        }
    }
    val front = { c: CameraCharacteristics -> c.get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_FRONT }
    return found.sortedBy { front(it.third) }.let { sorted ->
        var backs = 0
        var fronts = 0
        sorted.map { (camera, physical, c) ->
            val isFront = front(c)
            val n = if (isFront) ++fronts else ++backs
            val mm = c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS)?.firstOrNull()
            var label = (if (isFront) "Frontal" else "Traseira") + if (n > 1) " $n" else ""
            if (physical != null && mm != null) label += " (${String.format(java.util.Locale("pt", "BR"), "%.1f", mm)} mm)"
            Lens(if (physical == null) camera else "$camera:$physical", label, camera, physical, isFront)
        }
    }
}

@OptIn(ExperimentalCamera2Interop::class)
internal fun Lens.selector(): CameraSelector = CameraSelector.Builder()
    .addCameraFilter { infos -> infos.filter { Camera2CameraInfo.from(it).cameraId == camera } }
    .build()

/**
 * Um ponto da imagem em pé (como o computador a mostra) na imagem como o sensor a entrega, que
 * precisa girar [rotation] graus para ficar em pé.
 */
internal fun sensorPoint(x: Float, y: Float, rotation: Int): Pair<Float, Float> = when (((rotation % 360) + 360) % 360) {
    90 -> y to 1 - x
    180 -> 1 - x to 1 - y
    270 -> 1 - y to x
    else -> x to y
}
