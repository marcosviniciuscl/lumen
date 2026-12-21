package app.lumen.remote

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.widget.Toast
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.decodeFromString
import okhttp3.Request
import java.io.File

/** Versão do app que o computador distribui (`/app/android.json`). */
@Serializable
data class AppRelease(val versionCode: Long, val versionName: String = "", val size: Long = 0)

/**
 * Atualiza o app com o APK do próprio Lumen do computador: confere a versão,
 * baixa e pede ao Android para instalar. O Android sempre mostra a confirmação
 * (app fora da Play Store não instala escondido) e só aceita se o APK for
 * assinado com a mesma chave do app instalado.
 */
object Updater {
    /** Andamento da instalação, para a faixa do app mostrar. */
    sealed interface Install {
        data object Idle : Install
        data object Running : Install
        data class Failed(val message: String) : Install
    }

    val install = MutableStateFlow<Install>(Install.Idle)

    private const val PREFS = "lumen-update"
    private const val CHANNEL = "update"
    private const val NOTE_ID = 7070

    /**
     * Abriu numa versão nova: devolve o nome dela (uma vez só) para o app
     * avisar "Atualizado". Na primeira instalação não avisa.
     */
    fun justUpdated(c: Context): String? {
        val p = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val last = p.getLong("version", 0)
        p.edit().putLong("version", BuildConfig.VERSION_CODE.toLong()).apply()
        c.getSystemService(NotificationManager::class.java)?.cancel(NOTE_ID)
        return BuildConfig.VERSION_NAME.takeIf { last in 1 until BuildConfig.VERSION_CODE }
    }

    /** Atualizou: tenta reabrir o app e deixa uma notificação para abrir. */
    fun onInstalled(c: Context) {
        val open = c.packageManager.getLaunchIntentForPackage(c.packageName)?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK) ?: return
        // O Android 10+ costuma bloquear abrir sozinho; aí vale a notificação.
        runCatching { c.startActivity(open) }
        val nm = c.getSystemService(NotificationManager::class.java) ?: return
        nm.createNotificationChannel(NotificationChannel(CHANNEL, "Atualização do app", NotificationManager.IMPORTANCE_HIGH))
        val pi = PendingIntent.getActivity(c, 0, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val note = android.app.Notification.Builder(c, CHANNEL).setSmallIcon(android.R.drawable.stat_sys_download_done)
            .setContentTitle("Lumen atualizado")
            .setContentText("Versão ${BuildConfig.VERSION_NAME} instalada. Toque para abrir.")
            .setContentIntent(pi)
            .setAutoCancel(true)
            .build()
        runCatching { nm.notify(NOTE_ID, note) }
    }

    /** Versão maior que a instalada, ou `null`. */
    suspend fun check(client: LumenClient): AppRelease? = withContext(Dispatchers.IO) {
        val req = Request.Builder().url("${client.host.base}/app/android.json").build()
        runCatching {
            client.httpClient.newCall(req).execute().use { r ->
                if (!r.isSuccessful) return@use null
                LumenJson.decodeFromString<AppRelease>(r.body!!.string())
            }
        }.getOrNull()?.takeIf { it.versionCode > BuildConfig.VERSION_CODE }
    }

    suspend fun download(context: Context, client: LumenClient, release: AppRelease, progress: (Float) -> Unit): File =
        withContext(Dispatchers.IO) {
            val file = File(context.cacheDir, "lumen-update.apk")
            val req = Request.Builder().url("${client.host.base}/app/lumen.apk").build()
            client.httpClient.newCall(req).execute().use { r ->
                if (!r.isSuccessful) throw LumenException("O computador não mandou o app (${r.code})")
                val body = r.body!!
                val total = body.contentLength().takeIf { it > 0 } ?: release.size
                file.outputStream().use { out ->
                    body.byteStream().use { input ->
                        val buf = ByteArray(128 * 1024)
                        var got = 0L
                        while (true) {
                            val n = input.read(buf)
                            if (n < 0) break
                            out.write(buf, 0, n)
                            got += n
                            if (total > 0) progress((got.toFloat() / total).coerceIn(0f, 1f))
                        }
                    }
                }
            }
            file
        }

    /** Pode instalar? Se não, abre a tela do Android para permitir. */
    fun canInstall(context: Context): Boolean {
        if (context.packageManager.canRequestPackageInstalls()) return true
        context.startActivity(
            Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
        return false
    }

    /** Copia o APK para o instalador (fora da tela: são vários MB). */
    suspend fun install(context: Context, apk: File) = withContext(Dispatchers.IO) {
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(context.packageName)
            if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        installer.openSession(id).use { session ->
            session.openWrite("lumen.apk", 0, apk.length()).use { out ->
                apk.inputStream().use { it.copyTo(out) }
                session.fsync(out)
            }
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
            val intent = PendingIntent.getBroadcast(context, id, Intent(context, UpdateReceiver::class.java), flags)
            session.commit(intent.intentSender)
        }
    }
}

/** Resposta do instalador: pede a confirmação do usuário ou avisa o erro. */
class UpdateReceiver : BroadcastReceiver() {
    private fun fail(context: Context, msg: String) {
        Updater.install.value = Updater.Install.Failed(msg)
        Toast.makeText(context, msg, Toast.LENGTH_LONG).show()
    }

    override fun onReceive(context: Context, intent: Intent) {
        when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val confirm = (if (Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
                else intent.getParcelableExtra(Intent.EXTRA_INTENT)) ?: return
                context.startActivity(confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
            PackageInstaller.STATUS_SUCCESS -> Updater.onInstalled(context)
            PackageInstaller.STATUS_FAILURE_CONFLICT, PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> fail(
                context,
                "Não deu para atualizar: o app do computador foi assinado com outra chave. Desinstale e instale pelo QR de Configurações › Controle remoto.",
            )
            // Tocou em "Cancelar" na confirmação do Android.
            PackageInstaller.STATUS_FAILURE_ABORTED -> Updater.install.value = Updater.Install.Idle
            else -> fail(context, "Não deu para atualizar: ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "erro do Android"}")
        }
    }
}
