package app.lumen.remote

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.wifi.WifiManager
import android.os.BatteryManager

/** Bateria, temperatura e Wi-Fi do aparelho, para o computador acompanhar. */
internal data class PhoneHealth(val battery: Int?, val charging: Boolean, val temp: Float?, val signal: Int?)

internal fun phoneHealth(context: Context): PhoneHealth {
    // O Android guarda a última informação de bateria: ler não registra nada.
    val b = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
    val level = b?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
    val scale = b?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
    val temp = b?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0
    val status = b?.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
    val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager

    @Suppress("DEPRECATION")
    val rssi = runCatching { wifi?.connectionInfo?.rssi }.getOrNull()
    return PhoneHealth(
        battery = if (level >= 0 && scale > 0) level * 100 / scale else null,
        charging = status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL,
        temp = if (temp > 0) temp / 10f else null,
        // De -90 dBm (quase nada) a -40 dBm (do lado do roteador).
        signal = rssi?.takeIf { it > -127 }?.let { ((it + 90) * 2).coerceIn(0, 100) },
    )
}
