package app.lumen.remote

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

// Peças visuais das pranchas do app (docs/design/11*.png).

/** Título grande do topo de cada aba ("Ordem do culto", "Bíblia"…). */
@Composable
fun ScreenTitle(title: String, onBack: (() -> Unit)? = null, trailing: @Composable RowScope.() -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().padding(start = if (onBack != null) 4.dp else 20.dp, end = 16.dp, top = 18.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (onBack != null) IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Voltar") }
        Text(
            title, fontSize = if (onBack != null) 22.sp else 27.sp, fontWeight = FontWeight.ExtraBold,
            maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
        )
        trailing()
    }
}

/** Rótulo de seção em maiúsculas ("PRÓXIMO", "RECENTES"…). */
@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier, color: Color = C.dim) {
    Text(text.uppercase(), color = color, fontSize = 12.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = 1.5.sp, modifier = modifier)
}

/** Atraso da conexão com o computador ("● 8 ms"). */
@Composable
fun LatencyPill(client: LumenClient) {
    val status by client.status.collectAsStateWithLifecycle()
    val rtt by client.rtt.collectAsStateWithLifecycle()
    val (color, text) = when (status) {
        LumenClient.Status.Online -> C.ok to (rtt?.let { "● $it ms" } ?: "● conectado")
        LumenClient.Status.Connecting -> C.warn to "● conectando"
        LumenClient.Status.Offline -> C.live to "● sem conexão"
    }
    Text(
        text, color = color, fontSize = 13.sp, fontWeight = FontWeight.Bold,
        modifier = Modifier.clip(RoundedCornerShape(99.dp)).background(color.copy(alpha = 0.14f)).padding(horizontal = 14.dp, vertical = 7.dp),
    )
}

/** Linha de menu com ícone colorido, título, detalhe e seta (aba Mais). */
@Composable
fun MenuRow(icon: ImageVector, tint: Color, title: String, subtitle: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(C.s1).clickable(onClick = onClick).padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Box(Modifier.size(44.dp).clip(RoundedCornerShape(12.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Icon(icon, null, tint = tint, modifier = Modifier.size(22.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(title, fontWeight = FontWeight.Bold, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(subtitle, color = C.mu, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Icon(Icons.Filled.ChevronRight, null, tint = C.mu)
    }
}

/** Botão chato do design (fundo escuro ou roxo, cantos de 14 dp). */
@Composable
fun FlatButton(
    text: String,
    modifier: Modifier = Modifier,
    primary: Boolean = false,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    color: Color = if (primary) C.pr else C.s2,
    textColor: Color = if (primary) Color.White else C.tx,
    onClick: () -> Unit,
) {
    Row(
        modifier.height(44.dp).clip(RoundedCornerShape(12.dp)).background(if (enabled) color else color.copy(alpha = 0.4f))
            .clickable(enabled = enabled, onClick = onClick).padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        icon?.let { Icon(it, null, tint = textColor, modifier = Modifier.size(18.dp).padding(end = 2.dp)) }
        Text(
            (if (icon != null) " " else "") + text, color = if (enabled) textColor else textColor.copy(alpha = 0.5f),
            fontWeight = FontWeight.SemiBold, fontSize = 15.sp, maxLines = 1,
        )
    }
}

/** Ficha selecionável (versões da Bíblia, partes da música…). */
@Composable
fun Pill(text: String, on: Boolean, modifier: Modifier = Modifier, onColor: Color = C.prL, onClick: () -> Unit) {
    Box(
        modifier.height(36.dp).clip(RoundedCornerShape(12.dp))
            .background(if (on) onColor.copy(alpha = 0.18f) else C.s2).clickable(onClick = onClick).padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = if (on) onColor else C.mu, fontWeight = FontWeight.Bold, fontSize = 14.sp, maxLines = 1)
    }
}

/** Nome curto de uma parte da música para as fichas (Verso 1 → V1, Coro → C). */
fun shortLabel(label: String, index: Int): String {
    val l = label.trim()
    val num = Regex("\\d+").find(l)?.value.orEmpty()
    val low = l.lowercase()
    return when {
        low.startsWith("pré") || low.startsWith("pre") -> "PC"
        low.startsWith("verso") || low.startsWith("verse") || low.startsWith("estrofe") -> "V$num"
        low.startsWith("coro") || low.startsWith("refr") || low.startsWith("chorus") -> "C$num"
        low.startsWith("ponte") || low.startsWith("bridge") -> "P$num"
        low.startsWith("intro") -> "I"
        low.startsWith("final") || low.startsWith("outro") || low.startsWith("fim") -> "F"
        low.startsWith("tag") -> "T"
        // Bíblia ("Jo 3:16"): o número do versículo.
        l.contains(':') -> l.substringAfterLast(':')
        else -> "${index + 1}"
    }
}

/** Nome e cor de cada tipo de item do culto. */
fun kindInfo(kind: String): Pair<String, Color> = when (kind) {
    "song" -> "Música" to C.prL
    "bible" -> "Bíblia" to C.warn
    "image" -> "Imagem" to C.ok
    "video" -> "Vídeo" to C.live
    "audio" -> "Áudio" to Color(0xFF5CC8FF)
    "presentation" -> "Apresentação" to Color(0xFFFF8A65)
    else -> "Texto" to C.mu
}
