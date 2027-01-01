package app.lumen.remote

import org.junit.Assert.assertArrayEquals
import org.junit.Test
import java.nio.ByteBuffer

class CameraEncoderTest {
    private fun part(all: ByteArray, from: Int): ByteBuffer = ByteBuffer.wrap(all, from, all.size - from).slice()

    /** A câmera entrega as cores na ordem VU (NV21) e o chip quer UV (NV12), com linhas de outro tamanho. */
    @Test
    fun colorsGoToTheRightPlace() {
        // 2 linhas de 2 pontos; 4 bytes de cor e 2 de sobra por linha.
        val vu = byteArrayOf(21, 11, 22, 12, 0, 0, 23, 13, 24, 14)
        val uv = ByteArray(8)
        copyPlane(part(vu, 1), 6, 2, part(uv, 0), 4, 2, 2, 2)
        copyPlane(part(vu, 0), 6, 2, part(uv, 1), 4, 2, 2, 2)
        assertArrayEquals(byteArrayOf(11, 21, 12, 22, 13, 23, 14, 24), uv)
    }

    @Test
    fun separatedPlanes() {
        val out = ByteArray(6) { 9 }
        copyPlane(part(byteArrayOf(1, 2, 0, 3, 4), 0), 3, 1, part(out, 0), 4, 1, 2, 2)
        assertArrayEquals(byteArrayOf(1, 2, 9, 9, 3, 4), out)
        val apart = ByteArray(4)
        copyPlane(part(byteArrayOf(1, 7, 2, 7, 3, 7, 4), 0), 4, 2, part(apart, 0), 2, 1, 2, 2)
        assertArrayEquals(byteArrayOf(1, 2, 3, 4), apart)
    }
}
