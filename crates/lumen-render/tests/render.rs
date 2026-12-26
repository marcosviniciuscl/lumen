//! Desenha o telão fora da tela (sem janela) e confere os pixels.
//! Precisa de uma placa de vídeo (ou do Vulkan por software, lavapipe);
//! sem nenhuma, os testes avisam e passam.
//!
//! `LUMEN_RENDER_PNG=pasta` grava cada quadro em PNG para olhar.

use std::sync::Arc;

use lumen_core::model::{Alert, Background, LiveState, OutputMode, Slide, Transition};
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
fn alert_bar_at_the_bottom() {
    let Some(g) = gpu() else { return };
    let mut o = output(g);
    let mut st = state();
    st.alert = Some(Alert { text: "Mãe do Pedro, comparecer ao berçário".into() });
    o.set_state(st);
    let img = o.render_rgba();
    save("aviso", &img, 960, 540);
    // A etiqueta amarela "AVISO" à esquerda da faixa.
    let tag = (500..535).flat_map(|y| (24..70).map(move |x| (x, y))).filter(|&(x, y)| {
        let p = px(&img, 960, x, y);
        p[0] > 220 && p[1] > 150 && p[2] < 120
    });
    assert!(tag.count() > 50, "etiqueta do aviso");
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
        name: "Barras".into(),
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
        name: "Foto".into(),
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
