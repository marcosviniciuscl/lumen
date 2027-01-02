//! Desenha o telão fora da tela (sem janela) e confere os pixels.
//! Precisa de uma placa de vídeo (ou do Vulkan por software, lavapipe);
//! sem nenhuma, os testes avisam e passam.
//!
//! `LUMEN_RENDER_PNG=pasta` grava cada quadro em PNG para olhar.

use std::sync::Arc;

use lumen_core::model::{Background, LiveState, OutputMode, Slide, Transition};
use lumen_render::{Gpu, Output, Settings};

fn gpu() -> Option<Arc<Gpu>> {
    match Gpu::new(lumen_render::instance(), None) {
        Ok(g) => Some(Arc::new(g)),
        Err(e) => {
            eprintln!("sem placa de vídeo, pulando: {e}");
            None
        }
    }
}

fn output(gpu: Arc<Gpu>) -> Output {
    let mut o = Output::new(gpu, Settings { church: "Igreja Esperança".into(), ..Settings::default() }, Box::new(|_| None));
    o.resize(960, 540);
    o
}

fn state() -> LiveState {
    let mut st = LiveState { transition: Transition::Cut, ..Default::default() };
    st.wallpaper = Background::Gradient { from: "#141B3A".into(), to: "#3B1F52".into() };
    st.live_slide = Some(Slide {
        footer: Some("TE LOUVAREI · MINISTÉRIO IPIRANGA".into()),
        ..Slide::new("Coro", "Te louvarei\nno vale ou no monte")
    });
    st
}

fn px(img: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn save(name: &str, img: &[u8], w: u32, h: u32) {
    if let Ok(dir) = std::env::var("LUMEN_RENDER_PNG") {
        let p = std::path::Path::new(&dir).join(format!("{name}.png"));
        image::save_buffer(&p, img, w, h, image::ExtendedColorType::Rgba8).unwrap();
    }
}

#[test]
fn slide_text_over_gradient() {
    use lumen_core::style::TextStyle;
    let Some(g) = gpu() else { return };
    // Fundo das letras desligado: a letra fica sobre o papel de parede.
    let set = Settings { text: TextStyle { text_background_on: false, ..TextStyle::default() }, ..Default::default() };
    let mut o = Output::new(g, set, Box::new(|_| None));
    o.resize(960, 540);
    o.set_state(state());
    let img = o.render_rgba();
    save("slide", &img, 960, 540);
    // Canto de cima à esquerda: começo do degradê (#141B3A).
    let c = px(&img, 960, 2, 2);
    assert!((c[0] as i32 - 0x14).abs() < 12 && (c[2] as i32 - 0x3a).abs() < 12, "degradê: {c:?}");
    // No meio tem letra branca.
    let bright = (200..340).flat_map(|y| (200..760).map(move |x| (x, y))).filter(|&(x, y)| px(&img, 960, x, y)[0] > 230).count();
    assert!(bright > 500, "texto branco no meio: {bright} pixels");
}

#[test]
fn black_hides_everything_and_logo_shows_church() {
    let Some(g) = gpu() else { return };
    let mut o = output(g);
    let mut st = state();
    st.mode = OutputMode::Black;
    o.set_state(st.clone());
    let img = o.render_rgba();
    assert!(img.chunks(4).all(|p| p[0] < 3 && p[1] < 3 && p[2] < 3), "tela preta");
    st.mode = OutputMode::Logo;
    o.set_state(st);
    let img = o.render_rgba();
    save("logo", &img, 960, 540);
    // Só o nome da igreja, branco, no meio da tela; nada de cor (o quadrado roxo saiu).
    let row = |y: u32| (0..960).map(|x| px(&img, 960, x, y)).collect::<Vec<_>>();
    assert!(row(270).iter().any(|c| c[0] > 200 && c[1] > 200 && c[2] > 200), "nome da igreja no meio");
    let purple = img.chunks(4).position(|p| u16::from(p[2]) > u16::from(p[0]) + 20);
    assert!(purple.is_none(), "sem roxo: {:?}", purple.map(|i| (i % 960, i / 960, &img[i * 4..i * 4 + 4])));
}

#[test]
fn letterbox_on_a_4_3_screen() {
    let Some(g) = gpu() else { return };
    let mut o = output(g);
    o.resize(800, 600);
    o.set_state(state());
    let img = o.render_rgba();
    // Faixa preta em cima (o quadro 16:9 fica no meio).
    let c = px(&img, 800, 400, 10);
    assert!(c[0] < 3 && c[1] < 3 && c[2] < 3, "faixa preta: {c:?}");
}

/// Vídeo pela libmpv: gera um vídeo colorido com o ffmpeg e confere que os
/// quadros chegam ao telão. Sem libmpv ou ffmpeg, avisa e passa.
#[test]
fn video_frames_from_libmpv() {
    use lumen_core::model::{MediaRef, Playback};
    let Some(g) = gpu() else { return };
    if lumen_render::mpv::api().is_none() {
        eprintln!("sem libmpv, pulando");
        return;
    }
    let dir = tempdir();
    let file = dir.join("barras.mp4");
    let ok = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30", "-t", "3", "-pix_fmt", "yuv420p", "-y"])
        .arg(&file)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        eprintln!("sem ffmpeg, pulando");
        return;
    }
    let mut o = Output::new(g, Settings { media_dir: dir.clone(), ..Settings::default() }, Box::new(|_| None));
    o.resize(960, 540);
    let mut st = state();
    st.live_slide = None;
    st.live_media = Some(MediaRef {
        id: 1,
        kind: lumen_core::MediaKind::Video,
        file: "barras.mp4".into(),
        thumb: None,
        looped: true,
        duration_ms: 3000,
        name: "Barras".into(), volume: None,
    });
    st.playback = Playback { playing: true, position_ms: 0, at_ms: lumen_core::engine::now_ms(), volume: 100, muted: true };
    o.set_state(st);
    let start = std::time::Instant::now();
    let mut colorful = 0;
    let mut img = vec![];
    while start.elapsed() < std::time::Duration::from_secs(5) && colorful < 2000 {
        img = o.render_rgba();
        colorful = img.chunks(4).filter(|p| {
            let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            mx as i32 - mn as i32 > 80
        }).count();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    save("video", &img, 960, 540);
    assert!(colorful >= 2000, "quadros do vídeo na tela ({colorful} pixels coloridos)");
}

fn tempdir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("lumen-render-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A transparência da cor vale no texto (o rodapé fica a 75%).
#[test]
fn text_color_alpha_is_applied() {
    let Some(g) = gpu() else { return };
    let mut o = output(g);
    let mut st = state();
    st.wallpaper = Background::Color { color: "#000000".into() };
    st.live_slide = Some(Slide::new("x", ""));
    st.live_slide.as_mut().unwrap().text = "█".into();
    st.live_slide.as_mut().unwrap().footer = Some("██████".into());
    o.set_state(st);
    let img = o.render_rgba();
    save("alfa", &img, 960, 540);
    let max_in = |y0: u32, y1: u32| (y0..y1).flat_map(|y| (0..960).map(move |x| (x, y))).map(|(x, y)| px(&img, 960, x, y)[0]).max().unwrap();
    // O bloco do texto (branco cheio) fica no meio; o do rodapé, logo abaixo.
    let text = max_in(200, 290);
    let foot = max_in(300, 360);
    assert!(text > 245, "texto: {text}");
    assert!((170..215).contains(&foot), "rodapé a 75%: {foot}");
}

#[test]
fn text_style_moves_text_to_the_bottom_with_band() {
    use lumen_core::style::{TextPreset, TextPosition, TextStyle};
    let Some(g) = gpu() else { return };
    let set = Settings {
        text: TextStyle { position: TextPosition::Bottom, contrast: true, ..TextStyle::preset(TextPreset::Broadcast) },
        ..Default::default()
    };
    let mut o = Output::new(g, set, Box::new(|_| None));
    o.resize(960, 540);
    o.set_state(state());
    let img = o.render_rgba();
    save("estilo-rodape", &img, 960, 540);
    let white = |y0: u32, y1: u32| (y0..y1).flat_map(|y| (100..860).map(move |x| (x, y))).filter(|&(x, y)| px(&img, 960, x, y)[0] > 230).count();
    assert!(white(60, 260) < 50, "nada de texto em cima: {}", white(60, 260));
    assert!(white(330, 500) > 300, "texto embaixo: {}", white(330, 500));
    // Faixa escura atrás do texto (alto contraste), sem a cor do degradê.
    let band = px(&img, 960, 20, 420);
    assert!(band[0] < 30 && band[2] < 40, "faixa escura: {band:?}");
}

#[test]
fn own_background_replaces_the_wallpaper_behind_verses_and_songs() {
    use lumen_core::model::FooterKind;
    use lumen_core::style::TextStyle;
    let Some(g) = gpu() else { return };
    let verse = |st: &mut LiveState| {
        st.live_slide = Some(Slide {
            footer: Some("JOÃO 3:16 · BPM".into()),
            footer_kind: FooterKind::Reference,
            ..Slide::new("3:16", "Porque Deus amou o mundo")
        })
    };
    // Sem fundo: preto liso atrás do versículo, não o degradê.
    let mut o = output(g.clone());
    let mut st = state();
    verse(&mut st);
    o.set_state(st);
    let img = o.render_rgba();
    save("biblia-sem-fundo", &img, 960, 540);
    let c = px(&img, 960, 2, 2);
    assert!(c[0] < 8 && c[1] < 8 && c[2] < 8, "preto liso: {c:?}");

    // Música: o fundo das letras vem ligado (preto liso); desligado, volta o papel de parede.
    o.set_state(state());
    let c = px(&o.render_rgba(), 960, 2, 2);
    assert!(c[0] < 8 && c[1] < 8 && c[2] < 8, "preto liso na música: {c:?}");
    let off = Settings { text: TextStyle { text_background_on: false, ..TextStyle::default() }, ..Default::default() };
    let mut o2 = Output::new(g.clone(), off, Box::new(|_| None));
    o2.resize(960, 540);
    o2.set_state(state());
    let c = px(&o2.render_rgba(), 960, 2, 2);
    assert!((c[2] as i32 - 0x3a).abs() < 12, "degradê na música sem fundo próprio: {c:?}");

    // Imagem escolhida em Configurações › Bíblia.
    // Pasta própria: tempdir() é a mesma para os testes que rodam juntos.
    let dir = tempdir().join("biblia");
    std::fs::create_dir_all(&dir).unwrap();
    image::RgbaImage::from_pixel(64, 36, image::Rgba([200, 30, 30, 255])).save(dir.join("fundo.png")).unwrap();
    let set = Settings {
        media_dir: dir.clone(),
        text: TextStyle { bible_background: Some("fundo.png".into()), ..TextStyle::default() },
        ..Default::default()
    };
    let mut o = Output::new(g, set, Box::new(|_| None));
    o.resize(960, 540);
    let mut st = state();
    verse(&mut st);
    o.set_state(st);
    // A imagem carrega em outra thread: espera alguns quadros.
    let mut img = o.render_rgba();
    for _ in 0..50 {
        if px(&img, 960, 2, 2)[0] > 180 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        img = o.render_rgba();
    }
    save("biblia-imagem", &img, 960, 540);
    let c = px(&img, 960, 2, 2);
    assert!(c[0] > 180 && c[1] < 60, "imagem atrás do versículo: {c:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn last_on_air_covers_the_rest() {
    use lumen_core::interactive::Showing;
    use lumen_core::model::{Layer, MediaRef};
    use lumen_core::MediaKind;
    let Some(g) = gpu() else { return };
    let dir = tempdir().join("pilha");
    std::fs::create_dir_all(&dir).unwrap();
    image::RgbaImage::from_pixel(64, 36, image::Rgba([200, 30, 30, 255])).save(dir.join("foto.png")).unwrap();
    let mut o = Output::new(g, Settings { media_dir: dir.clone(), ..Default::default() }, Box::new(|_| None));
    o.resize(960, 540);
    let mut st = state();
    st.live_slide = None;
    st.live_media = Some(MediaRef {
        id: 1,
        kind: MediaKind::Image,
        file: "foto.png".into(),
        thumb: None,
        looped: false,
        duration_ms: 0,
        name: "Foto".into(), volume: None,
    });
    st.interactive.showing = Some(Showing::Countdown);

    // Ordem de antes: a contagem cobre a foto.
    o.set_state(st.clone());
    let mut img = o.render_rgba();
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        img = o.render_rgba();
    }
    save("pilha-contagem-por-cima", &img, 960, 540);
    let c = px(&img, 960, 4, 270);
    assert!(c[0] < 120, "contagem por cima: {c:?}");

    // A foto entrou depois: ela cobre a contagem.
    st.stack = vec![Layer::Text, Layer::Interactive, Layer::Media];
    o.set_state(st);
    let mut img = o.render_rgba();
    for _ in 0..30 {
        if px(&img, 960, 4, 270)[0] > 180 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        img = o.render_rgba();
    }
    save("pilha-foto-por-cima", &img, 960, 540);
    let c = px(&img, 960, 4, 270);
    assert!(c[0] > 180 && c[1] < 60, "foto por cima: {c:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// O player só de som: lista os aparelhos e toca o bipe do "Testar o som"
/// (com a saída nula, para o teste não fazer barulho).
#[test]
fn sound_track_lists_devices_and_plays_the_test_tone() {
    use lumen_render::mpv::{Player, PlayerOptions};
    let Some(api) = lumen_render::mpv::api() else {
        eprintln!("sem libmpv, pulando");
        return;
    };
    let mut p = Player::new(api, &PlayerOptions { audio: true, hwdec: false, video: false, device: Some("null".into()) }).unwrap();
    let devices = p.audio_devices();
    assert!(devices.iter().all(|d| d.name != "auto"), "{devices:?}");
    p.set("ao", "null");
    p.load("av://lavfi:sine=frequency=660:duration=0.7", false).unwrap();
    let mut pos = None;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        p.drain_events();
        pos = p.position_ms().filter(|ms| *ms > 0);
        if pos.is_some() {
            break;
        }
    }
    assert!(pos.is_some(), "o bipe não tocou");
}

/// Abrir já no ponto (queda, "Continuar projeção"): a posição certa vem logo no começo, sem
/// esperar a conferência de 5 s. E o arquivo seguinte, aberto do zero, começa do começo.
#[test]
fn player_opens_at_the_given_position() {
    use lumen_render::mpv::{Player, PlayerOptions};
    let Some(api) = lumen_render::mpv::api() else {
        eprintln!("sem libmpv, pulando");
        return;
    };
    // 20 s de silêncio em WAV (8 kHz, mono, 16 bits): arquivo de verdade, que dá para procurar.
    let dir = std::env::temp_dir().join(format!("lumen-render-start-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = |name: &str| {
        let data = 8_000u32 * 2 * 20;
        let mut b = Vec::with_capacity(44 + data as usize);
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes()); // PCM
        b.extend_from_slice(&1u16.to_le_bytes()); // mono
        b.extend_from_slice(&8_000u32.to_le_bytes());
        b.extend_from_slice(&16_000u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data.to_le_bytes());
        b.resize(44 + data as usize, 0);
        let path = dir.join(name);
        std::fs::write(&path, b).unwrap();
        path.to_string_lossy().into_owned()
    };
    let (a, b) = (wav("a.wav"), wav("b.wav"));
    let mut p = Player::new(api, &PlayerOptions { audio: true, hwdec: false, video: false, device: Some("null".into()) }).unwrap();
    p.set("ao", "null");
    let first_pos = |p: &mut Player| {
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(25));
            p.drain_events();
            if let Some(ms) = p.position_ms() {
                return ms;
            }
        }
        panic!("não abriu");
    };
    p.load_at(&a, false, 12_000).unwrap();
    p.set_paused(false);
    let at = first_pos(&mut p);
    assert!((12_000..12_600).contains(&at), "abriu em {at} ms");
    p.load(&b, false).unwrap();
    let at = first_pos(&mut p);
    assert!(at < 600, "o seguinte abriu em {at} ms");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quiz: sala de espera (QR, quantos e os nomes) e a contagem do automático no canto.
#[test]
fn quiz_lobby_and_auto_countdown() {
    use lumen_core::interactive::{InteractiveCommand as C, Question, QuizDef};
    let Some(g) = gpu() else { return };
    let set = Settings { quiz_url: Some("http://192.168.0.10:7070/quiz".into()), ..Default::default() };
    let mut o = Output::new(g, set, Box::new(|_| None));
    o.resize(960, 540);
    let now = lumen_core::engine::now_ms();
    let mut st = state();
    st.live_slide = None;
    let quiz = QuizDef {
        title: "Heróis da fé".into(),
        seconds: 20,
        auto: true,
        reveal_after: 3,
        next_after: 8,
        questions: vec![Question { text: "Quem foi lançado na cova dos leões?".into(), options: vec!["José".into(), "Daniel".into(), "Davi".into(), "Elias".into()], correct: 1 }],
    };
    st.interactive.apply(C::QuizLoad { quiz }, now).unwrap();
    let people = [("a", "Ana Paula"), ("b", "Equipe Leões"), ("c", "Pedro H."), ("d", "Mariana S."), ("e", "Jovens Rocha Viva")];
    let online = people.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    st.interactive.apply(C::QuizPresence { online }, now).unwrap();
    st.interactive.apply(C::QuizPresence { online: people[1..].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }, now).unwrap();
    let settle = |o: &mut Output| {
        let mut img = o.render_rgba();
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            img = o.render_rgba();
        }
        img
    };
    o.set_state(st.clone());
    let img = settle(&mut o);
    save("quiz-sala-de-espera", &img, 960, 540);
    // A moldura branca do QR, à esquerda.
    let c = px(&img, 960, 95, 110);
    assert!(c[0] > 240 && c[1] > 240 && c[2] > 240, "QR: {c:?}");

    // Todos responderam: "Resposta em 3" no canto de baixo à direita (dourado).
    st.interactive.apply(C::QuizNext, now).unwrap();
    for (id, _) in &people[1..] {
        st.interactive.apply(C::QuizVote { voter: id.to_string(), name: String::new(), option: 1 }, now).unwrap();
    }
    st.interactive.apply(C::QuizTick, now).unwrap();
    o.set_state(st);
    let img = settle(&mut o);
    save("quiz-resposta-em", &img, 960, 540);
    let c = px(&img, 960, 885, 490);
    assert!(c[0] > 230 && (150..210).contains(&c[1]) && c[2] < 110, "contagem dourada: {c:?}");
}

// ---------- Cenas ----------

use lumen_core::scenes::{Bus, Crop, Enter, Fit, Layer as SceneLayer, LayerKind, SceneDef, Strength};

/// Uma câmera que manda sempre o mesmo JPEG: metade esquerda vermelha, direita azul.
struct TwoColors(Vec<u8>);
impl lumen_render::FrameSource for TwoColors {
    fn poll(&mut self) -> Option<lumen_render::Frame> {
        Some(lumen_render::Frame::Jpeg(self.0.clone()))
    }
}

fn two_colors_jpeg() -> Vec<u8> {
    let img = image::RgbImage::from_fn(320, 180, |x, _| if x < 160 { image::Rgb([220, 30, 30]) } else { image::Rgb([30, 40, 220]) });
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&img).unwrap();
    out
}

fn scene_layer(id: &str, kind: LayerKind, x: f32, y: f32, w: f32, h: f32) -> SceneLayer {
    SceneLayer {
        id: id.into(),
        kind,
        x,
        y,
        w,
        h,
        visible: true,
        fit: Fit::Fill,
        radius: 0,
        border: Strength::None,
        shadow: Strength::None,
        mirror: false,
        enter: Enter::None,
        enter_ms: 400,
        crop: Crop::default(),
    }
}

/// Telão que segue as cenas, com a câmera "cel" ligada na vaga 1.
fn scene_output(g: Arc<Gpu>, layers: Vec<SceneLayer>) -> (Output, LiveState) {
    let cfg = lumen_core::stage::OutputConfig { scenes: true, ..Default::default() };
    let jpeg = two_colors_jpeg();
    let cams: lumen_render::CameraOpener = Box::new(move |id: &str| {
        (id == "cel").then(|| Box::new(TwoColors(jpeg.clone())) as Box<dyn lumen_render::FrameSource>)
    });
    let mut o = Output::new(g, Settings { cfg, church: "Igreja Esperança".into(), ..Settings::default() }, cams);
    o.resize(960, 540);
    let mut st = state();
    st.cameras = vec![lumen_core::model::Camera { id: "cel".into(), name: "Celular".into() }];
    st.scene_set.on = true;
    st.scene_set.scenes = vec![SceneDef { id: "a".into(), name: "A".into(), layers, auto: vec![], template: None, sound: Default::default(), audio: None }];
    st.buses = vec![Bus { output: "main".into(), program: "a".into(), preview: "a".into(), transition_ms: 0, last_ms: 0, held: None }];
    (o, st)
}

fn near(c: [u8; 4], want: [u8; 3], tol: i32) -> bool {
    (0..3).all(|i| (c[i] as i32 - want[i] as i32).abs() <= tol)
}

/// Câmera à esquerda e a projeção à direita; a câmera chega em YUV e vira RGB na placa.
#[test]
fn scene_camera_beside_projection() {
    let Some(g) = gpu() else { return };
    let cam = scene_layer("cam", LayerKind::Camera { source: Some("cel".into()), slot: 0 }, 0.0, 0.0, 50.0, 100.0);
    let proj = scene_layer("proj", LayerKind::Projection, 50.0, 25.0, 50.0, 50.0);
    let (mut o, st) = scene_output(g, vec![cam, proj]);
    o.set_state(st);
    let img = o.render_rgba();
    save("cena-camera-projecao", &img, 960, 540);
    // A câmera cobre a caixa (16:9 numa caixa alta: corta os lados, fica o meio).
    assert!(near(px(&img, 960, 100, 270), [220, 30, 30], 30), "vermelho à esquerda do meio: {:?}", px(&img, 960, 100, 270));
    assert!(near(px(&img, 960, 380, 270), [30, 40, 220], 30), "azul à direita do meio: {:?}", px(&img, 960, 380, 270));
    // Acima da caixa da projeção: nada (preto).
    assert!(near(px(&img, 960, 720, 60), [0, 0, 0], 3), "fora das camadas: {:?}", px(&img, 960, 720, 60));
    // Dentro da caixa da projeção (x 480..960, y 135..405): a letra, branca.
    let white = (135..405).flat_map(|y| (480..960).map(move |x| (x, y))).filter(|&(x, y)| px(&img, 960, x, y)[0] > 220).count();
    assert!(white > 300, "letra na caixa da projeção: {white}");
    // Fora da caixa, à direita, embaixo: preto.
    assert!(near(px(&img, 960, 720, 480), [0, 0, 0], 3), "embaixo da projeção: {:?}", px(&img, 960, 720, 480));
}

#[test]
fn scene_camera_mirror_and_crop() {
    let Some(g) = gpu() else { return };
    // Espelhada: o azul vai para a esquerda.
    let mut cam = scene_layer("cam", LayerKind::Camera { source: Some("cel".into()), slot: 0 }, 0.0, 0.0, 100.0, 100.0);
    cam.mirror = true;
    let (mut o, st) = scene_output(g.clone(), vec![cam.clone()]);
    o.set_state(st);
    let img = o.render_rgba();
    assert!(near(px(&img, 960, 100, 270), [30, 40, 220], 30), "espelho: {:?}", px(&img, 960, 100, 270));
    // Corte de 50% à esquerda (sem espelho): só a metade azul, esticada na caixa.
    cam.mirror = false;
    cam.crop = Crop { left: 50.0, top: 0.0, right: 0.0, bottom: 0.0 };
    let (mut o, st) = scene_output(g, vec![cam]);
    o.set_state(st);
    let img = o.render_rgba();
    save("cena-corte", &img, 960, 540);
    assert!(near(px(&img, 960, 40, 270), [30, 40, 220], 30), "corte: {:?}", px(&img, 960, 40, 270));
}

/// Cantos arredondados recortam a camada; a sombra escurece embaixo dela.
#[test]
fn scene_rounded_corners_and_shadow() {
    let Some(g) = gpu() else { return };
    let mut cam = scene_layer("cam", LayerKind::Camera { source: Some("cel".into()), slot: 0 }, 25.0, 25.0, 50.0, 50.0);
    cam.radius = 60;
    cam.shadow = Strength::Strong;
    cam.border = Strength::Strong;
    let back = scene_layer("bg", LayerKind::Projection, 0.0, 0.0, 100.0, 100.0);
    let (mut o, mut st) = scene_output(g, vec![back, cam]);
    st.wallpaper = Background::Color { color: "#808080".into() };
    st.live_slide = None;
    o.set_state(st);
    let img = o.render_rgba();
    save("cena-cantos", &img, 960, 540);
    // Caixa: x 240..720, y 135..405 (metade da escala). Raio 60 → 30 px aqui.
    // Bem no canto: fora da curva, o cinza de trás (e a sombra/contorno por cima).
    let corner = px(&img, 960, 243, 138);
    assert!(!near(corner, [220, 30, 30], 60), "canto recortado: {corner:?}");
    // Dentro, perto do canto mas já na curva: a câmera.
    assert!(near(px(&img, 960, 270, 165), [220, 30, 30], 40), "dentro: {:?}", px(&img, 960, 270, 165));
    // Embaixo da caixa: sombra (mais escuro que o cinza longe dela).
    let below = px(&img, 960, 480, 420);
    let far = px(&img, 960, 480, 525);
    assert!(below[0] + 15 < far[0], "sombra: {below:?} × {far:?}");
    // Contorno branco logo fora da borda esquerda.
    assert!(px(&img, 960, 238, 270)[0] > 170, "contorno: {:?}", px(&img, 960, 238, 270));
}

/// Cena sem projeção: o texto no ar não aparece; tela preta apaga tudo; a camada de
/// nome mostra o pregador e a câmera desligada mostra o aviso.
#[test]
fn scene_without_projection_black_and_name() {
    let Some(g) = gpu() else { return };
    let cam = scene_layer("cam", LayerKind::Camera { source: None, slot: 0 }, 0.0, 0.0, 100.0, 100.0);
    let name = scene_layer("nome", LayerKind::Name, 5.0, 80.0, 40.0, 10.0);
    let (mut o, mut st) = scene_output(g, vec![cam, name]);
    st.scene_set.speaker = "Pr. João Silva".into();
    o.set_state(st.clone());
    let img = o.render_rgba();
    save("cena-sem-camera", &img, 960, 540);
    // Vaga 2 sem câmera: o degradê marrom do aviso, não a câmera.
    let c = px(&img, 960, 20, 20);
    assert!(c[0] > c[2] && c[0] > 15, "aviso de sem câmera: {c:?}");
    // Nome: borda roxa à esquerda e letra branca.
    // Caixa do nome: x 96 px do quadro = 48 aqui; borda de 14 = 7 aqui.
    assert!(near(px(&img, 960, 51, 459), [0x7c, 0x5c, 0xff], 25), "borda do nome: {:?}", px(&img, 960, 51, 459));
    let white = (440..480).flat_map(|y| (130..400).map(move |x| (x, y))).filter(|&(x, y)| px(&img, 960, x, y)[0] > 220).count();
    assert!(white > 100, "nome escrito: {white}");
    st.mode = OutputMode::Black;
    o.set_state(st);
    let img = o.render_rgba();
    assert!(img.chunks(4).all(|p| p[0] < 3 && p[1] < 3 && p[2] < 3), "tela preta");
}

/// Trocar de cena (corte seco) mostra a nova; "Só projeção" fica igual ao telão sem cenas.
#[test]
fn scene_switch_and_plain_projection() {
    let Some(g) = gpu() else { return };
    let cam = scene_layer("cam", LayerKind::Camera { source: Some("cel".into()), slot: 0 }, 0.0, 0.0, 100.0, 100.0);
    let (mut o, mut st) = scene_output(g.clone(), vec![cam]);
    st.scene_set.scenes.push(SceneDef {
        id: "b".into(),
        name: "B".into(),
        layers: vec![scene_layer("proj", LayerKind::Projection, 0.0, 0.0, 100.0, 100.0)],
        auto: vec![],
        template: None,
        sound: Default::default(),
        audio: None,
    });
    o.set_state(st.clone());
    let img = o.render_rgba();
    assert!(near(px(&img, 960, 100, 270), [220, 30, 30], 30), "cena A: câmera");
    st.buses[0].program = "b".into();
    o.set_state(st.clone());
    let scene = o.render_rgba();
    // Igual ao telão sem cenas.
    let mut plain = output(g);
    plain.set_state(st);
    let direct = plain.render_rgba();
    let diff = scene.iter().zip(&direct).filter(|(a, b)| (**a as i32 - **b as i32).abs() > 2).count();
    assert!(diff < 50, "só projeção igual à projeção: {diff} diferentes");
}

/// Legenda (lower third) com a referência e o texto; logo pequeno no canto.
/// Foto de fundo: metade de cima vermelha, metade de baixo azul (400×200).
#[test]
fn scene_background_photo() {
    let Some(g) = gpu() else { return };
    let dir = tempdir().join("foto");
    std::fs::create_dir_all(&dir).unwrap();
    let img = image::RgbaImage::from_fn(400, 200, |_, y| if y < 100 { image::Rgba([220, 0, 0, 255]) } else { image::Rgba([0, 0, 220, 255]) });
    img.save(dir.join("foto.png")).unwrap();
    let photo = |zoom, pan_y, turn, dark| LayerKind::Photo { file: "foto.png".into(), zoom, pan_x: 50.0, pan_y, turn, dark };
    let shot = |g: &Arc<Gpu>, layer: SceneLayer| {
        let (_, st) = scene_output(g.clone(), vec![layer]);
        let cfg = lumen_core::stage::OutputConfig { scenes: true, ..Default::default() };
        let mut o = Output::new(g.clone(), Settings { cfg, media_dir: dir.clone(), ..Settings::default() }, Box::new(|_| None));
        o.resize(640, 360);
        o.set_state(st);
        // A foto carrega em outra thread.
        for _ in 0..300 {
            let img = o.render_rgba();
            if img.chunks(4).any(|p| p[0] > 90 || p[2] > 90) {
                return img;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("a foto não carregou");
    };
    let full = |kind| scene_layer("foto", kind, 0.0, 0.0, 100.0, 100.0);
    let i = shot(&g, full(photo(100, 50.0, 0, 0)));
    is(px(&i, 640, 320, 60), [220, 0, 0], "em cima");
    is(px(&i, 640, 320, 300), [0, 0, 220], "embaixo");
    let i = shot(&g, full(photo(200, 0.0, 0, 0)));
    is(px(&i, 640, 320, 300), [220, 0, 0], "ampliada, encostada em cima");
    let i = shot(&g, full(photo(100, 50.0, 1, 0)));
    is(px(&i, 640, 100, 180), [0, 0, 220], "girada: o de baixo vai para a esquerda");
    is(px(&i, 640, 540, 180), [220, 0, 0], "girada: o de cima vai para a direita");
    let mut l = full(photo(100, 50.0, 1, 0));
    l.mirror = true;
    let i = shot(&g, l);
    is(px(&i, 640, 100, 180), [220, 0, 0], "girada e espelhada");
    let i = shot(&g, full(photo(100, 50.0, 0, 50)));
    is(px(&i, 640, 320, 60), [110, 0, 0], "escurecida");
    let mut l = full(photo(100, 50.0, 0, 0));
    l.fit = Fit::Fit;
    let i = shot(&g, l);
    is(px(&i, 640, 320, 10), [0, 0, 0], "cabe inteira: sobra preto em cima");
    is(px(&i, 640, 320, 60), [220, 0, 0], "cabe inteira");
}

/// Imagem é uma camada comum: várias por cena, em qualquer lugar e ordem. O que é transparente deixa
/// ver a de baixo, mesmo escurecida.
#[test]
fn scene_images_stack_like_any_layer() {
    let Some(g) = gpu() else { return };
    let dir = tempdir().join("imagens");
    std::fs::create_dir_all(&dir).unwrap();
    image::RgbaImage::from_pixel(160, 90, image::Rgba([0, 0, 200, 255])).save(dir.join("fundo.png")).unwrap();
    // Metade esquerda verde, metade direita transparente.
    image::RgbaImage::from_fn(100, 100, |x, _| if x < 50 { image::Rgba([0, 200, 0, 255]) } else { image::Rgba([0, 0, 0, 0]) }).save(dir.join("arte.png")).unwrap();
    let photo = |file: &str, dark| LayerKind::Photo { file: file.into(), zoom: 100, pan_x: 50.0, pan_y: 50.0, turn: 0, dark };
    let cam = scene_layer("cam", LayerKind::Camera { source: Some("cel".into()), slot: 0 }, 0.0, 0.0, 50.0, 100.0);
    let layers = vec![scene_layer("a", photo("fundo.png", 0), 0.0, 0.0, 100.0, 100.0), cam, scene_layer("b", photo("arte.png", 50), 25.0, 25.0, 50.0, 50.0)];
    let (_, st) = scene_output(g.clone(), layers);
    let cfg = lumen_core::stage::OutputConfig { scenes: true, ..Default::default() };
    let mut o = Output::new(g, Settings { cfg, media_dir: dir, ..Settings::default() }, Box::new(|_| None));
    o.resize(640, 360);
    o.set_state(st);
    let mut img = o.render_rgba();
    for _ in 0..300 {
        if px(&img, 640, 600, 20)[2] > 90 && px(&img, 640, 260, 180)[1] > 60 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        img = o.render_rgba();
    }
    is(px(&img, 640, 600, 20), [0, 0, 200], "a de trás aparece fora da câmera");
    is(px(&img, 640, 260, 180), [0, 100, 0], "a da frente cobre a câmera, escurecida");
    is(px(&img, 640, 440, 180), [0, 0, 200], "o transparente não escurece o que está atrás");
}

#[test]
fn scene_caption_and_corner_logo() {
    let Some(g) = gpu() else { return };
    let cam = scene_layer("cam", LayerKind::Camera { source: Some("cel".into()), slot: 0 }, 0.0, 0.0, 100.0, 100.0);
    let mut cap = scene_layer("leg", LayerKind::Caption, 10.0, 72.0, 80.0, 20.0);
    cap.enter = Enter::SlideUp;
    let logo = scene_layer("logo", LayerKind::Logo, 78.0, 4.0, 18.0, 8.0);
    let (mut o, mut st) = scene_output(g, vec![cam, cap, logo]);
    st.live_slide = Some(Slide {
        footer: Some("João 3:16 · ARC".into()),
        footer_kind: lumen_core::model::FooterKind::Reference,
        ..Slide::new("3:16", "Porque Deus amou o mundo de tal maneira que deu o seu Filho unigênito, para que todo aquele que nele crê não pereça, mas tenha a vida eterna. E mais um pedaço para passar de três linhas na faixa.")
    });
    o.set_state(st);
    let img = o.render_rgba();
    save("cena-legenda", &img, 960, 540);
    // Faixa: x 192..1728, y 778..994 do quadro → 96..864, 389..497 aqui. Borda roxa à esquerda.
    assert!(near(px(&img, 960, 98, 440), [0x7c, 0x5c, 0xff], 30), "borda da legenda: {:?}", px(&img, 960, 98, 440));
    // Fundo escuro na faixa, por cima da câmera vermelha.
    let bg = px(&img, 960, 850, 400);
    assert!(bg[0] < 80, "fundo da faixa: {bg:?}");
    let white = (389..497).flat_map(|y| (120..860).map(move |x| (x, y))).filter(|&(x, y)| px(&img, 960, x, y)[0] > 220).count();
    assert!(white > 400, "texto da legenda: {white}");
    // Logo no canto: letra branca em cima à direita.
    let logo_px = (20..45).flat_map(|y| (750..920).map(move |x| (x, y))).filter(|&(x, y)| px(&img, 960, x, y)[1] > 200).count();
    assert!(logo_px > 30, "nome da igreja no canto: {logo_px}");
}

// ---------- Ritmo do telão, vídeo girado e a cópia para a prévia ----------

fn is(c: [u8; 4], want: [u8; 3], what: &str) {
    assert!(near(c, want, 16), "{what}: {c:?}, esperado {want:?}");
}

/// Câmera que manda um quadro só quando o teste pede.
struct OnDemand(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl lumen_render::FrameSource for OnDemand {
    fn poll(&mut self) -> Option<lumen_render::Frame> {
        self.0.swap(false, std::sync::atomic::Ordering::Relaxed).then(|| lumen_render::Frame::Jpeg(two_colors_jpeg()))
    }
}

/// Com a câmera no ar, o telão só desenha quando chega quadro novo.
#[test]
fn draws_only_when_a_camera_frame_arrives() {
    let Some(g) = gpu() else { return };
    let fresh = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let feed = fresh.clone();
    let mut o = Output::new(g, Settings::default(), Box::new(move |_| Some(Box::new(OnDemand(feed.clone())) as Box<dyn lumen_render::FrameSource>)));
    o.resize(960, 540);
    let mut st = state();
    st.live_slide = None;
    st.live_camera = Some("cel".into());
    st.transition = Transition::Cut;
    o.set_state(st);
    let img = o.render_rgba();
    is(px(&img, 960, 200, 270), [220, 30, 30], "câmera na tela");
    assert!(o.idle().is_some(), "nada novo: não desenha");
    fresh.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(o.idle().is_none(), "quadro novo: desenha");
    let img = o.render_rgba();
    is(px(&img, 960, 760, 270), [30, 40, 220], "o quadro que chegou não se perde");
    assert!(o.idle().is_some());
}

/// Tela, janela ou navegador: um quadro BGRA sem compressão (o alfa não conta).
struct Uncompressed(bool);

impl lumen_render::FrameSource for Uncompressed {
    fn poll(&mut self) -> Option<lumen_render::Frame> {
        std::mem::take(&mut self.0).then(|| {
            // Linhas com sobra no fim, como as do servidor gráfico.
            let mut data = vec![0u8; 7 + 1312 * 180];
            for y in 0..180 {
                for x in 0..320 {
                    let c = if x < 160 { [30, 30, 220, 0] } else { [220, 40, 30, 0] };
                    data[7 + y * 1312 + x * 4..][..4].copy_from_slice(&c);
                }
            }
            lumen_render::Frame::Raw(std::sync::Arc::new(lumen_frames::Raw { w: 320, h: 180, stride: 1312, start: 7, data }))
        })
    }
}

#[test]
fn uncompressed_frames_keep_their_colors() {
    let Some(g) = gpu() else { return };
    let mut o = Output::new(g, Settings::default(), Box::new(|_| Some(Box::new(Uncompressed(true)) as Box<dyn lumen_render::FrameSource>)));
    o.resize(960, 540);
    let mut st = state();
    st.live_slide = None;
    st.live_camera = Some("pc-janela".into());
    st.transition = Transition::Cut;
    o.set_state(st);
    let img = o.render_rgba();
    is(px(&img, 960, 200, 270), [220, 30, 30], "vermelho à esquerda");
    is(px(&img, 960, 760, 270), [30, 40, 220], "azul à direita");
}

/// Câmera a 30 quadros por segundo; conta quantos ficaram para trás.
struct Steady {
    start: std::time::Instant,
    sent: u64,
    skipped: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl lumen_render::FrameSource for Steady {
    fn poll(&mut self) -> Option<lumen_render::Frame> {
        let n = (self.start.elapsed().as_secs_f64() * 30.0) as u64 + 1;
        if n == self.sent {
            return None;
        }
        self.skipped.fetch_add(n - self.sent - 1, std::sync::atomic::Ordering::Relaxed);
        self.sent = n;
        Some(lumen_render::Frame::Jpeg(two_colors_jpeg()))
    }
}

/// A câmera manda 30 quadros por segundo e o telão desenha os 30 (antes, 20 a 24).
#[test]
fn camera_shows_every_frame() {
    let Some(g) = gpu() else { return };
    let skipped = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let count = skipped.clone();
    let open = move |_: &str| Some(Box::new(Steady { start: std::time::Instant::now(), sent: 0, skipped: count.clone() }) as Box<dyn lumen_render::FrameSource>);
    let mut o = Output::new(g, Settings::default(), Box::new(open));
    o.resize(960, 540);
    let mut st = state();
    st.live_slide = None;
    st.live_camera = Some("cel".into());
    st.transition = Transition::Cut;
    o.set_state(st);
    let _ = o.render_rgba();
    skipped.store(0, std::sync::atomic::Ordering::Relaxed);
    let (start, mut draws) = (std::time::Instant::now(), 0);
    while start.elapsed() < std::time::Duration::from_secs(2) {
        match o.idle() {
            Some(d) => std::thread::sleep(d),
            None => {
                let _ = o.render_rgba();
                draws += 1;
            }
        }
    }
    let lost = skipped.load(std::sync::atomic::Ordering::Relaxed);
    eprintln!("câmera: {} desenhos por segundo, {lost} quadros perdidos", draws / 2);
    // Folga para a máquina ocupada (os testes rodam juntos).
    assert!(draws >= 54 && lost <= 6, "{draws} desenhos em 2 s, {lost} quadros perdidos");
}

/// Gera um vídeo com o ffmpeg numa pasta de teste e o põe no ar, tocando em repetição.
fn on_air_video(name: &str, source: &str, rotate: Option<&str>) -> Option<(Output, std::path::PathBuf)> {
    let g = gpu()?;
    lumen_render::mpv::api()?;
    let dir = tempdir();
    let run = |args: &[&str]| std::process::Command::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-y"]).args(args).status().is_ok_and(|s| s.success());
    let (plain, file) = (dir.join(format!("{name}-antes.mp4")), dir.join(format!("{name}.mp4")));
    if !run(&["-f", "lavfi", "-i", source, "-t", "3", "-pix_fmt", "yuv420p", &plain.to_string_lossy()]) {
        eprintln!("sem ffmpeg, pulando");
        return None;
    }
    match rotate {
        Some(r) => assert!(run(&["-display_rotation", r, "-i", &plain.to_string_lossy(), "-c", "copy", &file.to_string_lossy()])),
        None => std::fs::rename(&plain, &file).unwrap(),
    }
    let mut o = Output::new(g, Settings { media_dir: dir.clone(), ..Settings::default() }, Box::new(|_| None));
    o.resize(960, 540);
    let mut st = state();
    st.live_slide = None;
    st.transition = Transition::Cut;
    st.live_media = Some(lumen_core::model::MediaRef {
        id: 1,
        kind: lumen_core::MediaKind::Video,
        file: format!("{name}.mp4"),
        thumb: None,
        looped: true,
        duration_ms: 3000,
        name: name.into(), volume: None, // com som "ligado" (mudo e em repetição seria fundo, que cobre a tela)
    });
    st.playback = lumen_core::model::Playback { playing: true, position_ms: 0, at_ms: lumen_core::engine::now_ms(), volume: 100, muted: false };
    o.set_state(st);
    Some((o, dir))
}

/// Telão que abre com o vídeo pausado (o projetor religou): mostra o quadro de onde parou e não anda.
/// Um segundo vermelho, um verde e um azul; pausado no meio do verde.
#[test]
fn paused_video_opens_paused() {
    let colors = "color=c=0xdc1e1e:size=320x180:rate=30:d=1[a];color=c=0x1edc28:size=320x180:rate=30:d=1[b];color=c=0x1e28dc:size=320x180:rate=30:d=1[c];[a][b][c]concat=n=3";
    let Some((mut o, dir)) = on_air_video("pausado", colors, None) else { return };
    let mut st = state();
    st.live_slide = None;
    st.transition = Transition::Cut;
    st.live_media = Some(lumen_core::model::MediaRef {
        id: 1,
        kind: lumen_core::MediaKind::Video,
        file: "pausado.mp4".into(),
        thumb: None,
        looped: false,
        duration_ms: 3000,
        name: "pausado".into(), volume: None,
    });
    // Pausado há um minuto, em 1,5 s.
    st.playback = lumen_core::model::Playback { playing: false, position_ms: 1500, at_ms: lumen_core::engine::now_ms() - 60_000, volume: 100, muted: false };
    o = {
        drop(o);
        let mut o = Output::new(gpu().unwrap(), Settings { media_dir: dir, ..Settings::default() }, Box::new(|_| None));
        o.resize(960, 540);
        o.set_state(st);
        o
    };
    let start = std::time::Instant::now();
    let mut img = o.render_rgba();
    while start.elapsed() < std::time::Duration::from_secs(5) && px(&img, 960, 480, 270)[..3].iter().all(|c| *c < 20) {
        std::thread::sleep(std::time::Duration::from_millis(15));
        img = o.render_rgba();
    }
    is(px(&img, 960, 480, 270), [30, 220, 40], "o quadro de onde parou");
    let shown = std::time::Instant::now();
    while shown.elapsed() < std::time::Duration::from_millis(1200) {
        std::thread::sleep(std::time::Duration::from_millis(30));
        img = o.render_rgba();
    }
    is(px(&img, 960, 480, 270), [30, 220, 40], "pausado não anda");
}

/// Vídeo de celular em pé (rotação marcada no arquivo): a libmpv derrubava o programa ao girar.
/// Metade esquerda vermelha e direita azul, girado 90° no sentido horário: vermelho em cima.
#[test]
fn phone_video_is_turned_upright() {
    let half = "color=c=0xdc1e1e:size=320x360:rate=30[a];color=c=0x1e28dc:size=320x360:rate=30[b];[a][b]hstack";
    for (rotate, top, bottom) in [("-90", [220, 30, 30], [30, 40, 220]), ("90", [30, 40, 220], [220, 30, 30])] {
        let Some((mut o, _dir)) = on_air_video(&format!("empe{rotate}"), half, Some(rotate)) else { return };
        let start = std::time::Instant::now();
        let mut img = o.render_rgba();
        while start.elapsed() < std::time::Duration::from_secs(5) && px(&img, 960, 480, 100)[..3].iter().all(|c| *c < 20) {
            std::thread::sleep(std::time::Duration::from_millis(15));
            img = o.render_rgba();
        }
        save(&format!("video-empe{rotate}"), &img, 960, 540);
        is(px(&img, 960, 480, 100), top, "em cima");
        is(px(&img, 960, 480, 440), bottom, "embaixo");
        assert!(px(&img, 960, 100, 270)[..3].iter().all(|c| *c < 10), "em pé: sobra preto dos lados");
    }
}

/// O vídeo anda no passo dele, sem segurar o desenho nem redesenhar à toa.
#[test]
fn video_keeps_its_own_pace() {
    let Some((mut o, _dir)) = on_air_video("passo", "testsrc2=size=640x360:rate=24", None) else { return };
    let _ = o.render_rgba();
    let warm = std::time::Instant::now();
    let (mut draws, mut worst, mut start) = (0, std::time::Duration::ZERO, None);
    while warm.elapsed() < std::time::Duration::from_millis(3500) {
        if let Some(d) = o.idle() {
            std::thread::sleep(d.min(std::time::Duration::from_millis(4)));
            continue;
        }
        let t = std::time::Instant::now();
        let _ = o.frame();
        if warm.elapsed() > std::time::Duration::from_millis(1500) {
            start.get_or_insert(t);
            draws += 1;
            worst = worst.max(t.elapsed());
        }
    }
    let rate = draws as f64 / start.unwrap().elapsed().as_secs_f64();
    eprintln!("{rate:.1} desenhos por segundo, o mais demorado {worst:?}");
    // 24 do vídeo e até 10 da conferência do estado.
    assert!((20.0..42.0).contains(&rate), "{rate:.1} desenhos por segundo");
    assert!(worst < std::time::Duration::from_millis(35), "o vídeo segurou o desenho por {worst:?}");
}

/// A cópia para a prévia sai igual ao telão, só menor, e o último quadro nunca fica para trás.
#[test]
fn mirror_copies_the_screen() {
    let Some(g) = gpu() else { return };
    let mut o = Output::new(g.clone(), Settings { mirror_fps: 30, ..Settings::default() }, Box::new(|_| None));
    o.resize(960, 540);
    let target = lumen_render::gpu::Tex::new(&g, 960, 540);
    let show = |o: &mut Output, color: &str| {
        let mut st = state();
        st.live_slide = None;
        st.wallpaper = lumen_core::model::Background::Color { color: color.into() };
        o.set_state(st);
        o.render(target.view(), lumen_render::wgpu::TextureFormat::Rgba8Unorm);
    };
    // Até a cópia chegar na cor esperada (o desenho pelo processador demora mais).
    let settle = |o: &mut Output, want: [u8; 3]| {
        let start = std::time::Instant::now();
        let mut last: Option<Vec<u8>> = None;
        while start.elapsed() < std::time::Duration::from_secs(5) && !last.as_ref().is_some_and(|c| near(px(c, 640, 320, 180), want, 16)) {
            last = o.take_mirror().or(last);
            if o.idle().is_none() {
                o.render(target.view(), lumen_render::wgpu::TextureFormat::Rgba8Unorm);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        last.expect("cópia pronta")
    };
    show(&mut o, "#dc1e1e");
    let copy = settle(&mut o, [220, 30, 30]);
    assert_eq!(copy.len(), (lumen_render::mirror::MIRROR_W * lumen_render::mirror::MIRROR_H * 4) as usize);
    is(px(&copy, 640, 320, 180), [220, 30, 30], "vermelho");
    // Duas mudanças coladas: a segunda cai dentro do intervalo e mesmo assim chega.
    show(&mut o, "#1edc1e");
    show(&mut o, "#1e28dc");
    is(px(&settle(&mut o, [30, 40, 220]), 640, 320, 180), [30, 40, 220], "a última mudança");
    o.set_settings(Settings::default());
    assert!(o.take_mirror().is_none());
}
