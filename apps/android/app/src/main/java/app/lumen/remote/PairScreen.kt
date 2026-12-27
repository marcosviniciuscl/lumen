package app.lumen.remote

import android.os.Build
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** Primeira vez neste computador: digitar o código de 4 números. */
@Composable
fun PairScreen(client: LumenClient, onDisconnect: () -> Unit, onPair: (camera: Boolean) -> Unit) {
    val error by client.pairError.collectAsStateWithLifecycle()
    var pin by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf(Build.MODEL ?: "Celular") }
    // Celular emprestado para filmar: entra como "Só câmera" e não vê mais nada.
    var camera by rememberSaveable { mutableStateOf(false) }
    val ready = pin.length == 4
    val send = {
        if (ready) {
            onPair(camera)
            client.pair(pin, name, camera)
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("Autorizar este celular", fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Text(
            "No computador, abra Configurações › Controle remoto e digite aqui o código de 4 números. " +
                "É só na primeira vez: depois o celular fica autorizado.",
            color = C.mu,
        )
        OutlinedTextField(
            value = pin,
            onValueChange = { v -> pin = v.filter(Char::isDigit).take(4) },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
            label = { Text("Código") },
            textStyle = TextStyle(fontSize = 34.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = 12.sp, textAlign = TextAlign.Center),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { send() }),
            isError = error != null,
        )
        OutlinedTextField(
            value = name,
            onValueChange = { name = it.take(60) },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
            label = { Text("Nome deste celular") },
            supportingText = { Text("Aparece na lista de celulares autorizados, no computador.") },
        )
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SectionLabel("Este celular vai")
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Pill("Controlar", on = !camera, modifier = Modifier.weight(1f).height(46.dp)) { camera = false }
                Pill("Só câmera", on = camera, modifier = Modifier.weight(1f).height(46.dp)) { camera = true }
            }
            Text(
                if (camera) "Abre direto na câmera e não mexe em mais nada. Para liberar mais, só pelo computador."
                else "O que ele pode fazer é escolhido no computador, em Configurações › Controle remoto.",
                color = C.mu, fontSize = 13.sp,
            )
        }
        error?.let { Text(it, color = C.live) }
        Button(onClick = send, enabled = ready, modifier = Modifier.fillMaxWidth().height(46.dp)) { Text("Autorizar") }
        TextButton(onClick = onDisconnect, modifier = Modifier.fillMaxWidth()) { Text("Escolher outro computador") }
    }
}
