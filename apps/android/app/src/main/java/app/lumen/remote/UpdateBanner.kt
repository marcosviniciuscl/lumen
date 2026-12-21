package app.lumen.remote

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.SystemUpdate
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.launch
import java.io.File

/**
 * Versão nova no computador: baixa sozinho em segundo plano e mostra o botão
 * para instalar (o Android exige a confirmação).
 */
@Composable
fun UpdateBanner(client: LumenClient) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val status by client.status.collectAsStateWithLifecycle()
    var release by remember { mutableStateOf<AppRelease?>(null) }
    var progress by remember { mutableFloatStateOf(0f) }
    var apk by remember { mutableStateOf<File?>(null) }
    var failed by remember { mutableStateOf<String?>(null) }
    var hidden by remember { mutableStateOf(false) }
    val installing by Updater.install.collectAsStateWithLifecycle()

    // Primeira abertura depois de atualizar: confirma que deu certo.
    LaunchedEffect(Unit) {
        Updater.justUpdated(ctx)?.let { client.reportError("App atualizado para a versão $it ✓") }
    }
    fun start(file: File) {
        if (!Updater.canInstall(ctx)) return
        Updater.install.value = Updater.Install.Running
        scope.launch {
            runCatching { Updater.install(ctx, file) }.onFailure {
                Updater.install.value = Updater.Install.Failed("Não deu para instalar: ${it.message}")
            }
        }
    }
    // Android 13+: pede para mostrar a notificação "Lumen atualizado" (o app fecha ao instalar).
    val askNotify = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { apk?.let { start(it) } }

    // Confere a cada conexão (o computador pode ter sido atualizado).
    LaunchedEffect(status) {
        if (status != LumenClient.Status.Online || apk != null) return@LaunchedEffect
        val r = Updater.check(client) ?: return@LaunchedEffect
        release = r
        failed = null
        try {
            apk = Updater.download(ctx, client, r) { progress = it }
        } catch (e: Exception) {
            failed = e.message ?: "Falha ao baixar"
        }
    }

    val r = release ?: return
    if (hidden) return
    Column(
        Modifier.fillMaxWidth().padding(12.dp, 8.dp).background(C.s2, RoundedCornerShape(14.dp)).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Icon(Icons.Filled.SystemUpdate, null, tint = C.pr, modifier = Modifier.size(22.dp))
            Column(Modifier.weight(1f)) {
                Text("Versão nova do app: ${r.versionName}", fontWeight = FontWeight.Bold, fontSize = 15.sp)
                Text(
                    when {
                        failed != null -> failed!!
                        installing is Updater.Install.Running ->
                            "Instalando… O app fecha sozinho por um instante. Se não abrir de novo, toque na notificação \"Lumen atualizado\" ou abra pelo ícone."
                        installing is Updater.Install.Failed -> (installing as Updater.Install.Failed).message
                        apk == null -> "Baixando do computador… ${(progress * 100).toInt()}%"
                        else -> "Pronta para instalar (leva alguns segundos). O app vai fechar e voltar atualizado."
                    },
                    color = C.mu, fontSize = 13.sp,
                )
            }
        }
        if (installing is Updater.Install.Running) LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
        else if (apk == null && failed == null) LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth())
        if (installing !is Updater.Install.Running) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            apk?.let { file ->
                Button(onClick = {
                    val needs = Build.VERSION.SDK_INT >= 33 &&
                        ContextCompat.checkSelfPermission(ctx, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
                    if (needs) askNotify.launch(Manifest.permission.POST_NOTIFICATIONS) else start(file)
                }) { Text(if (installing is Updater.Install.Failed) "Tentar de novo" else "Instalar agora") }
            }
            TextButton(onClick = { hidden = true }) { Text("Depois") }
        }
    }
}
