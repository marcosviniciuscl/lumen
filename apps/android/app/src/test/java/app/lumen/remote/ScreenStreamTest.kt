package app.lumen.remote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

class ScreenStreamTest {
    private fun packet(seq: Int, size: Int) =
        ByteBuffer.allocate(9 + size).putInt(seq).putShort(1280).putShort(720).put(1).put(ByteArray(size) { seq.toByte() }).array()

    private fun framed(seq: Int, size: Int): ByteArray {
        val p = packet(seq, size)
        return ByteBuffer.allocate(8 + p.size).put("LMN1".toByteArray()).putInt(p.size).put(p).array()
    }

    @Test
    fun readsTheFrameTheComputerSends() {
        val f = ScreenFrame.read(packet(7, 100))!!
        assertEquals(listOf(7, 1280, 720, 100), listOf(f.seq, f.width, f.height, f.size))
        assertTrue(f.key)
        val b = ByteBuffer.allocate(100)
        f.into(b)
        assertEquals(7, b.array()[99].toInt())
        assertNull(ScreenFrame.read(ByteArray(9)))
    }

    /** Os quadros chegam em pedaços de qualquer tamanho. */
    @Test
    fun splitsTheSrtStream() {
        val all = framed(1, 5000) + framed(2, 1) + framed(3, 3000)
        for (step in listOf(1, 7, 1316, all.size)) {
            val s = ScreenSplitter()
            val got = all.toList().chunked(step).flatMap { s.add(it.toByteArray(), it.size) }
            assertEquals("de $step em $step", listOf(1, 2, 3), got.map { ScreenFrame.read(it)!!.seq })
            assertEquals(3009, got[2].size)
        }
    }

    /** Um pedaço se perdeu no meio: o quadro estragado sai e os seguintes continuam. */
    @Test
    fun findsTheNextFrameAfterALoss() {
        val s = ScreenSplitter()
        val broken = framed(1, 5000).let { it.copyOfRange(0, 1316) + it.copyOfRange(2632, it.size) }
        val all = broken + framed(2, 3000) + framed(3, 3000)
        val seqs = all.toList().chunked(1316).flatMap { s.add(it.toByteArray(), it.size) }.map { ScreenFrame.read(it)!!.seq }
        assertEquals(3, seqs.last())
    }
}
