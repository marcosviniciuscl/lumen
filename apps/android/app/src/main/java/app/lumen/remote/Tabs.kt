package app.lumen.remote

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.MenuBook
import androidx.compose.material.icons.filled.Image
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.TextFields
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

fun kindIcon(kind: String) = when (kind) {
    "song" -> Icons.Filled.MusicNote
    "bible" -> Icons.AutoMirrored.Filled.MenuBook
    "video" -> Icons.Filled.Videocam
    "image", "presentation" -> Icons.Filled.Image
    "audio" -> Icons.Filled.MusicNote
    else -> Icons.Filled.TextFields
}

/** Roda uma ação do app; erro vira aviso. */
fun LumenClient.act(scope: kotlinx.coroutines.CoroutineScope, block: suspend LumenClient.() -> Unit) {
    scope.launch {
        runCatching { block() }.onFailure { e -> reportError(e.message ?: "Erro") }
    }
}

// ---------- Mídia ----------

@Composable
fun SearchField(value: String, onChange: (String) -> Unit, hint: String) {
    OutlinedTextField(
        value = value, onValueChange = onChange, singleLine = true,
        modifier = Modifier.fillMaxWidth().padding(16.dp, 12.dp),
        leadingIcon = { Icon(Icons.Filled.Search, null) },
        placeholder = { Text(hint) },
    )
}

@Composable
fun Empty(text: String) {
    Text(text, color = C.mu, modifier = Modifier.fillMaxWidth().padding(32.dp), fontSize = 14.sp)
}
