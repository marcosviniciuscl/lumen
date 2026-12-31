package app.lumen.remote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class StopTest {
    private val verse = ServiceItem(id = "b", kind = "bible", title = "1 João 3", slides = listOf(Slide(label = "3:16")))
    private val song = ServiceItem(id = "m", kind = "song", title = "Louvor", slides = listOf(Slide(label = "Coro")))
    private val video = MediaRef(kind = "video", name = "Avisos", file = "v.mp4")
    private val base = LiveState(service = Service(items = listOf(verse, song)))
    private fun type(s: Stop?) = s?.command?.get("type").toString().trim('"')

    @Test
    fun stopsWhatIsOnTop() {
        val s = base.copy(live = Cursor("b", 0), liveMedia = video, stack = listOf("text", "interactive", "media"))
        assertEquals("clear_media", type(stopTop(s)))
        val top = stopTop(s.copy(liveMedia = null))
        assertEquals("clear_text", type(top))
        assertEquals("1 João 3:16", top?.name)
        assertEquals("interactive_show", type(stopTop(s.copy(liveMedia = null, live = null, interactive = Interactive(showing = "quiz")))))
        assertEquals("hide_camera", type(stopTop(base.copy(liveCamera = "x"))))
        assertNull(stopTop(base))
    }

    @Test
    fun loopedBackgroundStaysBehind() {
        val loop = video.copy(looped = true)
        val s = base.copy(liveMedia = loop, live = Cursor("m", 0))
        assertEquals("clear_text", type(stopTop(s)))
        val music = MediaRef(kind = "audio", name = "Piano", file = "a.mp3")
        assertEquals("stop_audio", type(stopMedia(s.copy(liveAudio = music))))
        assertEquals("clear_media", type(stopTop(base.copy(liveMedia = loop))))
    }

    @Test
    fun bibleTabOnlyStopsVerses() {
        assertEquals("clear_text", type(stopVerse(base.copy(live = Cursor("b", 0)))))
        assertNull(stopVerse(base.copy(live = Cursor("m", 0))))
    }
}
