package app.lumen.remote

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.decodeFromString
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** O estado que o servidor manda de verdade (capturado do servidor de teste). */
class ModelTest {
    private fun fixture() = javaClass.classLoader!!.getResource("state.json")!!.readText()

    @Test
    fun decodesRealServerState() {
        val s = LumenJson.decodeFromString(LiveState.serializer(), fixture())
        assertEquals(1, s.service.items.size)
        val item = s.service.items[0]
        assertEquals("song", item.kind)
        assertEquals(3, item.slides.size)
        assertNotNull(s.live)
        assertEquals(item.id, s.live!!.item)
        assertEquals("Primeiro slide\npela rede", s.liveSlide!!.text)
        // O estado antigo ainda traz "alert" (o aviso saiu do Lumen): é ignorado.
        assertEquals("normal", s.mode)
        assertNull(s.liveMedia)
        assertEquals(40 * 60_000L, s.stage.preach.goalMs)
    }

    @Test
    fun buildsCommandsAsTheCoreExpects() {
        val c = cmd("go_live", "item" to "abc", "slide" to 2, "skip" to null)
        assertEquals("""{"type":"go_live","item":"abc","slide":2}""", c.toString())
        assertEquals("true", cmd("media_play", "audio" to true)["audio"]!!.jsonPrimitive.content)
    }

    @Test
    fun eachRoleSeesOnlyWhatIsItsOwn() {
        val full = listOf(Tab.Live, Tab.Bible, Tab.Scenes, Tab.Media, Tab.More)
        for (role in listOf("admin", "operator", null)) assertEquals("$role", full, tabsFor(accessOf(role), scenes = true))
        assertEquals(full - Tab.Scenes, tabsFor(accessOf("operator"), scenes = false))
        assertEquals(listOf(Tab.Live, Tab.Songs, Tab.More), tabsFor(accessOf("musician"), scenes = true))
        assertEquals(listOf(Tab.Preach, Tab.Bible, Tab.More), tabsFor(accessOf("preacher"), scenes = true))
        assertEquals("Só câmera", roleLabel("camera"))
    }

    @Test
    fun modeFollowsTheRoleAndStaysUntilThePersonLeaves() {
        fun mode(role: String?, chosen: Mode) = modeFor(accessOf(role), chosen)
        for (chosen in Mode.entries) {
            // Só câmera e só tela: não importa o que estava escolhido.
            assertEquals(Mode.Camera, mode("camera", chosen))
            assertEquals(Mode.Screen, mode("display", chosen))
            assertEquals(Mode.Control, mode("musician", chosen))
            // Operador (e antes de o computador dizer a função): vale o escolhido, que fica.
            for (role in listOf("operator", "admin", null)) {
                assertEquals(chosen, mode(role, chosen))
                assertTrue(keepsMode(accessOf(role), chosen))
            }
        }
        assertEquals(Mode.Screen, mode("preacher", Mode.Screen))
        assertEquals(Mode.Control, mode("preacher", Mode.Camera))
        assertTrue(keepsMode(Access.Preacher, Mode.Screen))
        // A função trocada esquece a câmera: devolvida, o celular volta para o controle.
        for (role in listOf("camera", "display", "musician", "preacher")) assertFalse(role, keepsMode(accessOf(role), Mode.Camera))
    }

    @Test
    fun scenePhotoSurvivesTheQuickAdjust() {
        // Como o Rust manda a camada (números com ponto) e o que volta ao salvar.
        val json = """{"id":"s","name":"S","layers":[
            {"id":"foto","type":"photo","file":"a.jpg","zoom":150,"pan_x":20.5,"pan_y":50.0,"turn":1,"dark":30,"x":0.0,"y":0.0,"w":100.0,"h":100.0},
            {"id":"camera","type":"camera","slot":0,"x":2.0,"y":26.5,"w":47.0,"h":47.0},
            {"id":"projecao","type":"projection","x":51.0,"y":26.5,"w":47.0,"h":47.0}],"auto":[],"template":null}"""
        val sc = LumenJson.decodeFromString<SceneDef>(json)
        for (layout in listOf("full", "side", "6040", "corner")) {
            val out = rebuild(sc, layout, withName = false, withProj = true, withLogo = false, source = null)
            assertEquals(layout, sc.layers[0], out.layers[0])
            assertEquals(layout, 0, out.layers.count { it.type == "background" })
        }
        val back = LumenJson.encodeToString(SceneLayer.serializer(), sc.layers[0])
        assertEquals(sc.layers[0], LumenJson.decodeFromString(SceneLayer.serializer(), back))
        assertEquals(true, back.contains("\"pan_x\":20.5") && back.contains("\"file\":\"a.jpg\""))
    }

    @Test
    fun quickAdjustKeepsEveryImageInItsPlace() {
        fun l(id: String, type: String, x: Float, w: Float) = SceneLayer(id = id, type = type, x = x, y = x, w = w, h = w, file = "$id.png".takeIf { type == "photo" })
        val sc = SceneDef(id = "s", name = "S", layers = listOf(
            l("fundo", "background", 0f, 100f), l("quadro", "photo", 10f, 80f), l("camera", "camera", 0f, 40f), l("arte", "photo", 70f, 20f),
        ))
        val out = rebuild(sc, "side", withName = false, withProj = true, withLogo = false, source = null).layers
        // A de trás não cobre a tela: o fundo escuro continua embaixo dela.
        assertEquals(listOf("background", "photo", "camera", "projection", "photo"), out.map { it.type })
        assertEquals(listOf("quadro", "arte"), out.filter { it.type == "photo" }.map { it.id })
    }

    @Test
    fun scenePhotoFillsAndFits() {
        val l = SceneLayer(id = "foto", type = "photo", x = 0f, y = 0f, w = 100f, h = 100f)
        // `+ 0f`: -0.0 e 0.0 são o mesmo lugar.
        fun rect(iw: Float, ih: Float, l: SceneLayer) = photoRect(200f, 100f, iw, ih, l).map { it + 0f }
        assertEquals(listOf(0f, -50f, 200f, 200f), rect(50f, 50f, l))
        assertEquals(listOf(50f, 0f, 100f, 100f), rect(50f, 50f, l.copy(fit = "fit")))
        assertEquals(listOf(-200f, 0f, 400f, 200f), rect(200f, 100f, l.copy(zoom = 200, panX = 100f, panY = 0f)))
    }

    @Test
    fun parsesTypedAddresses() {
        assertEquals(Host("192.168.0.10", "192.168.0.10", 7070), Saved.parse(" 192.168.0.10 "))
        assertEquals(7071, Saved.parse("http://10.0.0.2:7071/#/output/main")!!.port)
        assertNull(Saved.parse(""))
    }

    @Test
    fun playbackAndTimerAdvanceOnlyWhenRunning() {
        val p = Playback(playing = true, positionMs = 1000, atMs = 10_000)
        assertEquals(3000, p.position(12_000))
        assertEquals(1000, p.copy(playing = false).position(99_999))
        assertEquals(5000, Timer(running = true, elapsedMs = 2000, atMs = 0).elapsed(3000))
    }

    @Test
    fun parsesPhoneCamerasAndUploadReply() {
        val s = LumenJson.decodeFromString<LiveState>(
            """{"revision":3,"cameras":[{"id":"c1","name":"Galaxy"}],"live_camera":"c1","novo_campo":1}""",
        )
        assertEquals("Galaxy", s.cameras.single().name)
        assertEquals("c1", s.liveCamera)
        val m = LumenJson.decodeFromString<MediaItem>(
            """{"id":1,"kind":"image","name":"Foto","file":"a.jpg","thumb":null,"width":0,"height":0,"duration_ms":0,"size_bytes":4,"background":false,"looped":false}""",
        )
        assertEquals("Foto", m.name)
    }

    private fun state(json: String) = LumenJson.decodeFromString(LiveState.serializer(), json)

    @Test
    fun cameraOnAirSeesTheSceneOnAir() {
        val scenes = """"scene_set":{"slots":["cel-1"],"scenes":[
            {"id":"so","name":"Só projeção","layers":[{"id":"p","type":"projection","x":0,"y":0,"w":100,"h":100}]},
            {"id":"pa","name":"Pastor","layers":[{"id":"c","type":"camera","slot":0,"x":0,"y":0,"w":100,"h":100}]}]}"""
        val off = state("""{$scenes,"buses":[{"output":"main","program":"so","preview":"pa"}]}""")
        assertEquals(false, off.cameraOnAir("cel-1"))
        val inScene = state("""{$scenes,"buses":[{"output":"main","program":"pa","preview":"so"}]}""")
        assertEquals(true, inScene.cameraOnAir("cel-1"))
        assertEquals(false, inScene.cameraOnAir("cel-2"))
        assertEquals(true, state("""{"live_camera":"cel-2"}""").cameraOnAir("cel-2"))
    }

    @Test
    fun bibleVersionFallsBackToTheFirstInstalled() {
        val versions = listOf(BibleVersion("BPM", "Bíblia Pública"), BibleVersion("ARC", "Almeida"))
        assertEquals("ARC", state("""{"bible_version":"arc"}""").bibleVersionIn(versions))
        assertEquals("BPM", state("""{"bible_version":"NVI"}""").bibleVersionIn(versions))
        assertEquals("BPM", state("{}").bibleVersionIn(versions))
        assertNull(state("{}").bibleVersionIn(emptyList()))
    }

    @Test
    fun reusedItemFollowsTheCore() {
        val items = listOf(
            ServiceItem("a", "song", "Fixa", source = "7"),
            ServiceItem("b", "video", "Vídeo", source = "3", adhoc = true),
        )
        // Na hora: qualquer igual já no culto.
        assertEquals("a", reusedItem(cmd("add_song", "song_id" to 7, "adhoc" to true), items)?.id)
        assertEquals("b", reusedItem(cmd("add_media", "media_id" to 3, "adhoc" to true), items)?.id)
        // De propósito: só o que entrou na hora (passa a ficar); o fixo ganha outro.
        assertNull(reusedItem(cmd("add_song", "song_id" to 7), items))
        assertEquals("b", reusedItem(cmd("add_media", "media_id" to 3), items)?.id)
        // Música 3 não é o vídeo 3.
        assertNull(reusedItem(cmd("add_song", "song_id" to 3, "adhoc" to true), items))
        assertNull(reusedItem(cmd("add_text", "title" to "x"), items))
    }

    @Test
    fun computerIsTheSameInAnotherNetwork() {
        val home = Host("Notebook", "192.168.0.10", 7070, "abc")
        val church = Host("Notebook (2)", "10.0.0.151", 7070, "abc")
        assertTrue(sameComputer(home, church))
        assertFalse(sameComputer(home, church.copy(id = "xyz", name = "Notebook")))
        // Lumen antigo (sem identificação): vale o nome.
        assertTrue(sameComputer(home, Host("Notebook", "10.0.0.151", 7070)))
        assertFalse(sameComputer(home, Host("Som", "10.0.0.151", 7070)))
    }

    @Test
    fun authorizationIsFoundByTheComputerFirst() {
        // A do endereço continua valendo: é onde os apps antigos guardavam.
        assertEquals(
            listOf("token#id:abc", "token:10.0.0.151:7070", "token#name:Notebook"),
            tokenKeys(Host("Notebook", "10.0.0.151", 7070, "abc")),
        )
        // Endereço digitado: ainda não se sabe o nome nem a identificação.
        val typed = Saved.parse("10.0.0.151")!!
        assertEquals(listOf("token:10.0.0.151:7070"), tokenKeys(typed))
        val hello = LumenJson.parseToJsonElement("""{"type":"hello","app":"lumen","version":"0.2.5","name":"Notebook","id":"abc"}""") as JsonObject
        assertEquals(Host("Notebook", "10.0.0.151", 7070, "abc"), hello.computerAt(typed))
        val old = LumenJson.parseToJsonElement("""{"type":"hello","app":"lumen","version":"0.2.4","name":"Notebook"}""") as JsonObject
        assertEquals(Host("Notebook", "10.0.0.151", 7070), old.computerAt(typed))
    }
}
