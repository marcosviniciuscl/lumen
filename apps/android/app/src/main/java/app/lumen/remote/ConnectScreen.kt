package app.lumen.remote

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Computer
import androidx.compose.material.icons.filled.WbSunny
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** Primeira tela: achar o computador com o Lumen. */
@Composable
fun ConnectScreen(onConnect: (Host) -> Unit) {
    val ctx = LocalContext.current
    val hosts by remember { discoverLumen(ctx) }.collectAsStateWithLifecycle(emptyList())
    var manual by remember { mutableStateOf("") }
    val parsed = Saved.parse(manual)

    Column(
        Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(Modifier.height(24.dp))
        Box(
            Modifier.size(64.dp).clip(RoundedCornerShape(18.dp))
                .background(Brush.linearGradient(listOf(Color(0xFF9B7BFF), Color(0xFF5B3FE0)))),
            contentAlignment = Alignment.Center,
        ) { Icon(Icons.Filled.WbSunny, null, tint = Color.White, modifier = Modifier.size(34.dp)) }
        Text("Lumen", fontSize = 30.sp, fontWeight = FontWeight.ExtraBold)
        Text(
            "Controle a projeção pelo celular. O celular e o computador precisam estar na mesma rede Wi-Fi.",
            color = C.mu,
        )

        Text("COMPUTADORES NA REDE", color = C.dim, fontSize = 12.sp, fontWeight = FontWeight.Bold)
        if (hosts.isEmpty()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                Text("Procurando…", color = C.mu)
            }
        }
        hosts.forEach { h ->
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(C.s2)
                    .clickable { onConnect(h) }.padding(16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Icon(Icons.Filled.Computer, null, tint = C.prL)
                Column(Modifier.weight(1f)) {
                    Text(h.name, fontWeight = FontWeight.SemiBold)
                    Text("${h.address}:${h.port}", color = C.mu, fontSize = 13.sp)
                }
                Text("Conectar", color = C.prL, fontWeight = FontWeight.Bold)
            }
        }

        Text("OU DIGITE O ENDEREÇO", color = C.dim, fontSize = 12.sp, fontWeight = FontWeight.Bold,
            modifier = Modifier.padding(top = 8.dp))
        OutlinedTextField(
            value = manual,
            onValueChange = { manual = it },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
            placeholder = { Text("Ex.: 192.168.0.10") },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { parsed?.let(onConnect) }),
        )
        Button(onClick = { parsed?.let(onConnect) }, enabled = parsed != null, modifier = Modifier.fillMaxWidth().height(50.dp)) {
            Text("Conectar")
        }
        Text(
            "Não aparece? No Lumen do computador, ligue Configurações › Controle remoto. O endereço aparece em Telas › TV / Navegador.",
            color = C.dim, fontSize = 13.sp,
        )
    }
}
