package app.lumen.remote

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Mesmas cores do tema escuro do Lumen no computador.
object C {
    val bg = Color(0xFF0B0D12)
    val s1 = Color(0xFF12151C)
    val s2 = Color(0xFF1A1E27)
    val s3 = Color(0xFF252A36)
    val tx = Color(0xFFE8EAF0)
    val mu = Color(0xFF9AA0B2)
    val dim = Color(0xFF6F7587)
    val pr = Color(0xFF7C5CFF)
    val prL = Color(0xFFA48BFF)
    val live = Color(0xFFFF4D5E)
    val warn = Color(0xFFFFB547)
    val ok = Color(0xFF3DD68C)
}

@Composable
fun LumenTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = C.pr,
            onPrimary = Color.White,
            secondary = C.prL,
            background = C.bg,
            onBackground = C.tx,
            surface = C.s1,
            onSurface = C.tx,
            surfaceVariant = C.s2,
            onSurfaceVariant = C.mu,
            surfaceContainer = C.s1,
            surfaceContainerHigh = C.s2,
            surfaceContainerHighest = C.s3,
            outline = C.s3,
            error = C.live,
        ),
        content = content,
    )
}
