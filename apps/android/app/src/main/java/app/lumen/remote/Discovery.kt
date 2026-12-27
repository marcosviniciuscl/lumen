package app.lumen.remote

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import java.util.ArrayDeque

/**
 * Acha computadores com o Lumen na rede local pelo mDNS (`_lumen._tcp`),
 * o mesmo anúncio que o servidor faz. Emite a lista atualizada.
 */
fun discoverLumen(context: Context): Flow<List<Host>> = callbackFlow {
    val nsd = context.getSystemService(Context.NSD_SERVICE) as NsdManager
    val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
    // Alguns aparelhos só recebem multicast com esta trava ligada.
    val lock = wifi.createMulticastLock("lumen").apply { setReferenceCounted(false); acquire() }
    val found = linkedMapOf<String, Host>()
    // O Android só resolve um serviço por vez: fila.
    val queue = ArrayDeque<NsdServiceInfo>()
    var resolving = false

    fun next() {
        if (resolving) return
        val info = queue.pollFirst() ?: return
        resolving = true
        @Suppress("DEPRECATION")
        nsd.resolveService(info, object : NsdManager.ResolveListener {
            override fun onResolveFailed(s: NsdServiceInfo, errorCode: Int) {
                resolving = false
                next()
            }

            override fun onServiceResolved(s: NsdServiceInfo) {
                @Suppress("DEPRECATION")
                val addr = s.host?.hostAddress
                if (addr != null && !addr.contains(':')) {
                    val id = s.attributes["id"]?.let { String(it, Charsets.UTF_8) } ?: ""
                    found[s.serviceName] = Host(s.serviceName, addr, s.port, id)
                    trySend(found.values.toList())
                }
                resolving = false
                next()
            }
        })
    }

    val listener = object : NsdManager.DiscoveryListener {
        override fun onDiscoveryStarted(serviceType: String) {}
        override fun onDiscoveryStopped(serviceType: String) {}
        override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {}
        override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {}
        override fun onServiceFound(info: NsdServiceInfo) {
            queue.addLast(info)
            next()
        }

        override fun onServiceLost(info: NsdServiceInfo) {
            if (found.remove(info.serviceName) != null) trySend(found.values.toList())
        }
    }
    trySend(emptyList())
    nsd.discoverServices("_lumen._tcp", NsdManager.PROTOCOL_DNS_SD, listener)
    awaitClose {
        runCatching { nsd.stopServiceDiscovery(listener) }
        lock.release()
    }
}

/** Último computador usado, para reconectar ao abrir o app. */
object Saved {
    private fun prefs(c: Context) = c.getSharedPreferences("lumen", Context.MODE_PRIVATE)

    fun load(c: Context): Host? {
        val p = prefs(c)
        val addr = p.getString("address", null) ?: return null
        return Host(p.getString("name", addr) ?: addr, addr, p.getInt("port", 7070), p.getString("id", "") ?: "")
    }

    fun save(c: Context, h: Host) {
        prefs(c).edit().putString("name", h.name).putString("address", h.address).putInt("port", h.port).putString("id", h.id).apply()
    }

    /** Autorizações que podem valer neste computador, da mais provável para a menos. */
    fun tokens(c: Context, h: Host): List<String> = tokenKeys(h).mapNotNull { prefs(c).getString(it, null) }.distinct()

    /** O computador aceitou este celular: guarda quem ele é, onde está e a autorização. */
    fun authorized(c: Context, h: Host, token: String?) {
        save(c, h)
        if (token == null) return
        prefs(c).edit().apply { tokenKeys(h).forEach { putString(it, token) } }.apply()
    }

    /** Id fixo deste celular como câmera (reconectar não cria outra câmera). */
    fun cameraId(c: Context): String {
        val p = prefs(c)
        return p.getString("camera_id", null) ?: java.util.UUID.randomUUID().toString().also {
            p.edit().putString("camera_id", it).apply()
        }
    }

    fun forget(c: Context) {
        // Esquece só o último computador; as autorizações ficam.
        prefs(c).edit().remove("name").remove("address").remove("port").remove("id").remove("role").apply()
    }

    /** Função que o computador deu a este celular: o app já abre no lugar certo, antes de conectar. */
    fun role(c: Context): String? = prefs(c).getString("role", null)

    fun setRole(c: Context, role: String?) = prefs(c).edit().putString("role", role).apply()

    /** Modo escolhido (câmera, tela): fechar o app não sai dele. */
    fun mode(c: Context): Mode = Mode.entries.firstOrNull { it.name == prefs(c).getString("mode", null) } ?: Mode.Control

    fun setMode(c: Context, mode: Mode) = prefs(c).edit().putString("mode", mode.name).apply()

    /** "192.168.0.10" ou "192.168.0.10:7070" → Host. */
    fun parse(text: String): Host? {
        val t = text.trim().removePrefix("http://").removePrefix("https://").substringBefore('/')
        if (t.isEmpty()) return null
        val host = t.substringBefore(':')
        val port = t.substringAfter(':', "7070").toIntOrNull() ?: return null
        return Host(host, host, port)
    }
}
