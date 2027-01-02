package app.lumen.remote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AutoRateTest {
    @Test
    fun goesDownOnAWeakNetworkAndBackWhenItImproves() {
        val r = AutoRate()
        assertEquals(4_000_000, r.bitrate)
        // Um engasgo só não muda nada.
        r.second(10, 20)
        r.second(30, 0)
        assertEquals(4_000_000, r.bitrate)
        repeat(20) { r.second(8, 22) }
        assertTrue(r.atBottom)
        assertEquals(24, r.fps)
        repeat(8) { r.second(24, 0) }
        assertEquals(1_500_000, r.bitrate)
        // Subiu e caiu em seguida: da próxima espera o dobro.
        repeat(2) { r.second(8, 20) }
        assertTrue(r.atBottom)
        repeat(8) { r.second(24, 0) }
        assertTrue(r.atBottom)
        repeat(8) { r.second(24, 0) }
        assertEquals(1_500_000, r.bitrate)
        repeat(200) { r.second(30, 0) }
        assertEquals(6_000_000, r.bitrate)
    }
}
