package app.lumen.remote

import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import okhttp3.Request
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.io.FileInputStream

class PhoneVideoTest {
    /** O computador pede o índice (no fim do arquivo) e depois pula: só o pedaço pedido vai. */
    @Test
    fun servesTheWholeVideoAndPieces() {
        val bytes = ByteArray(300_000) { (it * 31 % 251).toByte() }
        val f = File.createTempFile("video", ".mp4").apply { writeBytes(bytes); deleteOnExit() }
        val video = Served("video/mp4", f.length()) { FileInputStream(f) }
        val server = mediaServer { if (it == "v/abc") video else null }
        server.start(wait = false)
        try {
            val port = runBlocking { server.engine.resolvedConnectors().first().port }
            val http = OkHttpClient()
            fun get(path: String, range: String? = null) = http.newCall(
                Request.Builder().url("http://127.0.0.1:$port/$path").apply { if (range != null) header("Range", "bytes=$range") }.build(),
            ).execute()

            get("v/abc").use {
                assertEquals(200, it.code)
                assertEquals("bytes", it.header("Accept-Ranges"))
                assertArrayEquals(bytes, it.body!!.bytes())
            }
            get("v/abc", "1000-1999").use {
                assertEquals(206, it.code)
                assertEquals("bytes 1000-1999/300000", it.header("Content-Range"))
                assertArrayEquals(bytes.copyOfRange(1000, 2000), it.body!!.bytes())
            }
            get("v/abc", "250000-").use { assertArrayEquals(bytes.copyOfRange(250_000, 300_000), it.body!!.bytes()) }
            get("v/outra").use { assertEquals(404, it.code) }
        } finally {
            server.stop(0, 200)
        }
    }
}
