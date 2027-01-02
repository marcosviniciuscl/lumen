package app.lumen.remote

import org.junit.Assert.assertEquals
import org.junit.Test

class SensorPointTest {
    @Test
    fun aPointOnTheUprightImageFindsItsPlaceOnTheSensor() {
        // Canto de cima à esquerda da imagem em pé.
        assertEquals(0f to 0f, sensorPoint(0f, 0f, 0))
        assertEquals(0f to 1f, sensorPoint(0f, 0f, 90))
        assertEquals(1f to 1f, sensorPoint(0f, 0f, 180))
        assertEquals(1f to 0f, sensorPoint(0f, 0f, 270))
    }
}
