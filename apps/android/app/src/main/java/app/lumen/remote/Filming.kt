package app.lumen.remote

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.app.admin.DeviceAdminReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/** A única coisa que o app pede como "administrador do dispositivo": bloquear a tela. */
class ScreenAdmin : DeviceAdminReceiver()

/** Mantém o app, a câmera e o Wi-Fi acordados enquanto filma, também com a tela apagada. */
class FilmingService : Service() {
    private var wifi: WifiManager.WifiLock? = null
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val type = if (Build.VERSION.SDK_INT >= 30) ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA else 0
        // Sem a permissão da câmera o Android recusa: a câmera só não segue com a tela apagada.
        if (runCatching { ServiceCompat.startForeground(this, NOTE_ID, note(), type) }.isFailure) {
            stopSelf()
            return START_NOT_STICKY
        }
        if (wifi == null) {
            @Suppress("DEPRECATION")
            val mode = if (Build.VERSION.SDK_INT >= 29) WifiManager.WIFI_MODE_FULL_LOW_LATENCY else WifiManager.WIFI_MODE_FULL_HIGH_PERF
            wifi = (applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager)
                .createWifiLock(mode, "lumen:camera").apply { setReferenceCounted(false); acquire() }
            awake = (getSystemService(Context.POWER_SERVICE) as PowerManager)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "lumen:camera").apply { setReferenceCounted(false); acquire(MAX_MS) }
        }
        return START_NOT_STICKY
    }

    private fun note(): Notification {
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(CHANNEL, "Câmera", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 3, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.presence_video_online)
            .setContentTitle("Lumen está filmando")
            .setContentText("A imagem vai para o computador, mesmo com a tela apagada.")
            .setContentIntent(open)
            .setOngoing(true)
            .build()
    }

    override fun onDestroy() {
        wifi?.release()
        awake?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    companion object {
        private const val CHANNEL = "camera"
        private const val NOTE_ID = 72
        private const val MAX_MS = 6 * 60 * 60_000L

        fun start(context: Context) {
            runCatching { ContextCompat.startForegroundService(context, Intent(context, FilmingService::class.java)) }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, FilmingService::class.java))
        }
    }
}
