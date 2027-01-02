// Sem janela de terminal no Windows em produção.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod awake;
mod battery;
mod browser;
mod debug;
mod preview;
mod sound;
#[cfg(test)]
mod ui_guard;
mod capture;
mod config;
mod convert;
mod hardware;
#[cfg(windows)]
mod job;
mod launch;
mod launcher_link;
mod main_window;
mod media;
mod midi;
mod monitors;
mod mouse;
mod native;
mod notices;
mod phone_cam;
mod phone_screen;
mod place;
mod present;
mod raw;
mod screens;
mod screencap;
mod status;
mod suggest;
mod tray;
mod tunnel;
mod webview_guard;

use lumen_core::perf::{self, PerfSettings, Recommendation};
use lumen_core::{
    bible, reference, BibleVersion, Command, Db, Engine, GeneralSettings, LiveState, Song, SongSummary,
};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

pub(crate) struct AppState {
    pub(crate) engine: Arc<Engine>,
    pub(crate) server: Mutex<Option<lumen_server::ServerHandle>>,
}

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ---------- Estado ao vivo ----------

#[tauri::command]
fn get_state(st: State<AppState>) -> LiveState {
    st.engine.snapshot()
}

#[tauri::command]
fn apply(st: State<AppState>, cmd: Command) -> CmdResult<()> {
    st.engine.apply(cmd).map_err(err)
}

// ---------- Músicas ----------

#[tauri::command]
fn search_songs(st: State<AppState>, query: String) -> CmdResult<Vec<SongSummary>> {
    st.engine.db().search_songs(&query, 200).map_err(err)
}

#[tauri::command]
fn get_song(st: State<AppState>, id: i64) -> CmdResult<Song> {
    st.engine.db().get_song(id).map_err(err)
}

#[tauri::command]
fn save_song(st: State<AppState>, song: Song) -> CmdResult<i64> {
    let existed = song.id != 0;
    let id = st.engine.db().save_song(&song).map_err(err)?;
    if existed {
        // Atualiza a música em qualquer lugar da ordem do culto.
        st.engine.apply(Command::RefreshSong { song_id: id }).map_err(err)?;
    }
    Ok(id)
}

#[tauri::command]
fn delete_song(st: State<AppState>, id: i64) -> CmdResult<()> {
    st.engine.db().delete_song(id).map_err(err)
}

// ---------- Bíblia ----------

#[tauri::command]
fn bible_versions(st: State<AppState>) -> CmdResult<Vec<BibleVersion>> {
    st.engine.db().bible_versions().map_err(err)
}

#[tauri::command]
fn bible_books() -> Vec<(u8, &'static str)> {
    bible::BOOKS.iter().map(|b| (b.number, b.name)).collect()
}

/// Mostra o capítulo inteiro da referência (para o operador escolher), e diz
/// quais versículos foram pedidos.
#[tauri::command]
fn bible_lookup(st: State<AppState>, reference: String, version: String) -> CmdResult<reference::Lookup> {
    reference::lookup(&st.engine.db(), &reference, &version).map_err(err)
}

#[derive(Serialize)]
struct ImportedBible {
    abbrev: String,
    name: String,
    verses: usize,
}

/// Importa Bíblia de um arquivo: JSON (uma versão, precisa de sigla e nome)
/// ou dump SQL no modelo `versoes`/`livros`/`versiculos` (todas as versões do
/// arquivo de uma vez; sigla e nome vêm do próprio arquivo). O SQL não é
/// executado: o Lumen só lê os dados dos INSERTs.
#[tauri::command]
async fn import_bible(app: AppHandle, path: String, abbrev: String, name: String) -> CmdResult<Vec<ImportedBible>> {
    let engine = app.state::<AppState>().engine.clone();
    let done = tauri::async_runtime::spawn_blocking(move || -> CmdResult<Vec<ImportedBible>> {
        let data = std::fs::read_to_string(&path).map_err(err)?;
        let mut out = Vec::new();
        if lumen_core::mysql_bible::looks_like_mysql_bible(&data) {
            let versions = lumen_core::mysql_bible::parse(&data).map_err(err)?;
            drop(data);
            for v in versions {
                // Uma versão por vez, para não segurar o banco o tempo todo.
                let n = engine.db().import_verses(&v.abbrev, &v.name, "", false, &v.verses).map_err(err)?;
                out.push(ImportedBible { abbrev: v.abbrev, name: v.name, verses: n });
            }
        } else {
            if abbrev.trim().is_empty() {
                return Err("informe a sigla da versão (ex.: ARA) para arquivos JSON".into());
            }
            let books = bible::parse_json_bible(&data).map_err(err)?;
            let n = engine.db().import_bible(&abbrev, &name, &books).map_err(err)?;
            out.push(ImportedBible { abbrev: abbrev.trim().to_uppercase(), name, verses: n });
        }
        Ok(out)
    })
    .await
    .map_err(err)??;
    let _ = app.emit("bibles", ());
    Ok(done)
}

#[tauri::command]
fn delete_bible(app: AppHandle, abbrev: String) -> CmdResult<()> {
    app.state::<AppState>().engine.db().delete_bible(&abbrev).map_err(err)?;
    let _ = app.emit("bibles", ());
    Ok(())
}

// ---------- Telas ----------

#[derive(Serialize)]
struct MonitorInfo {
    index: usize,
    name: String,
    width: u32,
    height: u32,
    primary: bool,
}

#[tauri::command]
fn monitors(app: AppHandle) -> CmdResult<Vec<MonitorInfo>> {
    let primary = app.primary_monitor().map_err(err)?.map(|m| (m.position().x, m.position().y));
    Ok(app
        .available_monitors()
        .map_err(err)?
        .iter()
        .enumerate()
        .map(|(index, m)| MonitorInfo {
            index,
            name: m.name().cloned().unwrap_or_else(|| format!("Tela {}", index + 1)),
            width: m.size().width,
            height: m.size().height,
            primary: Some((m.position().x, m.position().y)) == primary,
        })
        .collect())
}

/// Abre (ou move) o telão principal no monitor escolhido (pelo índice).
/// `monitor = None` abre numa janela comum, útil para testar com uma tela só.
/// Devolve `true` quando ficou em tela cheia.
#[tauri::command]
fn open_output(app: AppHandle, monitor: Option<usize>) -> CmdResult<bool> {
    let target = match monitor {
        Some(i) => Some(app.available_monitors().map_err(err)?.into_iter().nth(i).ok_or("monitor não encontrado")?),
        None => None,
    };
    let cfg = screens::outputs(&app.state::<AppState>()).into_iter().next().unwrap_or_default();
    screens::show(&app, &cfg, target)
}

#[tauri::command]
fn close_output(app: AppHandle) -> CmdResult<()> {
    app.state::<native::Native>().close("main");
    if let Some(w) = app.get_webview_window("output") {
        w.close().map_err(err)?;
    }
    Ok(())
}

#[derive(Serialize)]
struct ServerInfo {
    port: Option<u16>,
    /// Endereço deste computador na rede local, para digitar no celular se a
    /// descoberta automática não funcionar.
    ip: Option<String>,
    /// Controle pelo navegador (iPhone) e o QR dele.
    remote: Option<String>,
    remote_qr: Option<String>,
}

#[tauri::command]
fn server_info(st: State<AppState>) -> ServerInfo {
    let port = st.server.lock().ok().and_then(|s| s.as_ref().filter(|h| !h.addr.ip().is_loopback()).map(|h| h.addr.port()));
    let ip = local_ip();
    let remote = port.zip(ip.as_deref()).map(|(p, ip)| format!("http://{ip}:{p}/controle"));
    let remote_qr = remote.as_deref().and_then(screens::qr_svg);
    ServerInfo { port, ip, remote, remote_qr }
}

/// IP da placa de rede usada para sair da rede local. Nenhum pacote é enviado:
/// "conectar" um socket UDP só escolhe a rota.
pub(crate) fn local_ip() -> Option<String> {
    if let Some(ip) = config::chosen_interface() {
        return Some(ip);
    }
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.168.0.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

// ---------- Pareamento de celulares ----------

#[tauri::command]
fn get_pairing(st: State<AppState>) -> CmdResult<lumen_core::Pairing> {
    lumen_core::Pairing::load(&st.engine.db()).map_err(err)
}

/// Gera outro código (os aparelhos já pareados continuam).
#[tauri::command]
fn new_pin(st: State<AppState>) -> CmdResult<lumen_core::Pairing> {
    let db = st.engine.db();
    let mut p = lumen_core::Pairing::load(&db).map_err(err)?;
    p.pin = lumen_core::pairing::new_pin();
    p.save(&db).map_err(err)?;
    Ok(p)
}

#[tauri::command]
fn set_pairing_required(st: State<AppState>, required: bool) -> CmdResult<lumen_core::Pairing> {
    let db = st.engine.db();
    let mut p = lumen_core::Pairing::load(&db).map_err(err)?;
    p.require = required;
    p.save(&db).map_err(err)?;
    Ok(p)
}

/// Tira a autorização de um aparelho (perde o controle na hora).
#[tauri::command]
fn remove_device(st: State<AppState>, token: String) -> CmdResult<lumen_core::Pairing> {
    let db = st.engine.db();
    let mut p = lumen_core::Pairing::load(&db).map_err(err)?;
    p.remove(&token);
    p.save(&db).map_err(err)?;
    Ok(p)
}

// ---------- Configurações gerais ----------

fn load_general(db: &Db) -> GeneralSettings {
    let mut g = GeneralSettings::load(db).unwrap_or_default();
    if !g.setup_done && g.computer_name == "Lumen" {
        if let Some(host) = sysinfo::System::host_name().filter(|h| !h.is_empty()) {
            g.computer_name = host;
        }
    }
    g
}

#[tauri::command]
fn get_general(st: State<AppState>) -> GeneralSettings {
    load_general(&st.engine.db())
}

#[tauri::command]
async fn set_general(app: AppHandle, settings: GeneralSettings) -> CmdResult<()> {
    let st = app.state::<AppState>();
    let before = load_general(&st.engine.db());
    tracing::debug!(target: "lumen::config", "configurações gerais: {}", debug::changes(&before, &settings));
    settings.save(&st.engine.db()).map_err(err)?;
    config::apply_log(&settings);
    config::set_interface(settings.network.interface.clone());
    awake::apply(&app, &settings);
    sound::settings_changed(&app, &settings);
    preview::settings_changed(&app, &settings);
    if before.audio_device != settings.audio_device && !sound::browser_routed(&app) {
        browser::audio_changed(&app);
    }
    if before.sound != settings.sound {
        browser::mix_changed(&app);
    }
    app.emit("general", &settings).map_err(err)?;
    settings_changed(&app);
    let server_changed = before.remote_enabled != settings.remote_enabled
        || before.computer_name != settings.computer_name
        || before.network.port != settings.network.port
        || before.network.mdns != settings.network.mdns;
    let running = st.server.lock().map(|s| s.is_some()).unwrap_or(false);
    if server_changed || (settings.remote_enabled && !running) {
        restart_server(app.clone()).await;
    }
    Ok(())
}

/// Avisa as telas pela rede que alguma configuração mudou.
pub(crate) fn settings_changed(app: &AppHandle) {
    if let Ok(s) = app.state::<AppState>().server.lock() {
        if let Some(h) = s.as_ref() {
            h.settings_changed();
        }
    }
    native::refresh(app);
}

/// A interface para as telas pela rede: a mesma embutida no programa. No
/// modo de desenvolvimento ela não está embutida, então vem de `dist/`
/// (rode `npm run build` uma vez).
fn web_assets(app: &AppHandle) -> lumen_server::AssetFn {
    let app = app.clone();
    let dist = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
    std::sync::Arc::new(move |path: &str| {
        if path.contains("..") {
            return None;
        }
        if let Some(a) = app.asset_resolver().get(path.to_string()) {
            return Some(lumen_server::Asset { mime: a.mime_type().to_string(), bytes: a.bytes().to_vec() });
        }
        let bytes = std::fs::read(dist.join(path)).ok()?;
        Some(lumen_server::Asset { mime: mime_for(path).into(), bytes })
    })
}

fn mime_for(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

/// Liga, desliga ou reinicia o servidor de rede conforme as configurações.
async fn restart_server(app: AppHandle) {
    let st = app.state::<AppState>();
    let old = st.server.lock().ok().and_then(|mut s| s.take());
    if old.is_some() {
        drop(old);
        // Dá tempo de a porta ser liberada.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    let general = load_general(&st.engine.db());
    // Controle pelo celular desligado: o servidor só atende este computador
    // (as janelas daqui usam para mostrar câmeras).
    let remote = general.remote_enabled;
    if !remote {
        tracing::info!("controle pelo celular desligado: servidor só local");
    }
    let cfg = lumen_server::Config {
        announce: remote && general.network.mdns,
        bind: if remote { std::net::Ipv4Addr::UNSPECIFIED.into() } else { std::net::Ipv4Addr::LOCALHOST.into() },
        media_dir: media::media_dir(&app).ok(),
        assets: Some(web_assets(&app)),
        android: screens::android_dir(&app),
        on_upload: Some({
            let app = app.clone();
            std::sync::Arc::new(move |m: &lumen_core::MediaItem| {
                // O balão "Chegou do celular" a interface mostra.
                notices::add(&app, notices::Level::Info, "media", &format!("Chegou do celular: {}", m.name), "", false);
                // A janela do operador gera a miniatura e descobre a duração.
                let _ = app.emit("media_uploaded", m.clone());
                let _ = app.emit("media", ());
                if m.kind == lumen_core::MediaKind::Video {
                    convert::look_at_new(&app, vec![m.id]);
                }
            })
        }),
        on_presentation: Some({
            let app = app.clone();
            std::sync::Arc::new(move |p: &lumen_core::present::Presentation| {
                notices::add(&app, notices::Level::Info, "media", &format!("Apresentação chegou do celular: {}", p.title), "Está em Mídia › Apresentações.", true);
                let _ = app.emit("presentations", ());
            })
        }),
        // Celulares e telas que conectam: central de notificações.
        decoder: Some(phone_cam::decoder()),
        screen_video: Some(phone_screen::source(&app)),
        adb: remote.then(|| lumen_core::tools::program("adb")),
        on_event: Some({
            let app = app.clone();
            let engine = st.engine.clone();
            std::sync::Arc::new(move |ev: lumen_server::NetEvent| net_notice(&app, &engine, ev))
        }),
        // Celular entrou no modo tela: aparece já em Telas e saídas.
        on_outputs: Some({
            let app = app.clone();
            std::sync::Arc::new(move |list: &[lumen_core::OutputConfig]| {
                let _ = app.emit("outputs", list);
            })
        }),
        ..lumen_server::Config::new(&general.computer_name, if general.network.port == 0 { lumen_server::DEFAULT_PORT } else { general.network.port })
    };
    match lumen_server::start(st.engine.clone(), cfg).await {
        Ok(server) => {
            if let Ok(mut slot) = st.server.lock() {
                *slot = Some(server);
            }
            capture::register_all(&app);
            native::register_mirrors(&app);
            // Link público ligado: aponta para a porta do quiz nova.
            tunnel::server_changed(&app);
        }
        Err(e) => tracing::error!("servidor de rede não iniciou: {e}"),
    }
    // Na primeira vez (com o servidor no ar, se ele subiu): religa as fontes
    // deste computador que estavam ligadas quando o Lumen fechou, como o OBS.
    static RESTORED: std::sync::Once = std::sync::Once::new();
    RESTORED.call_once(|| capture::restore(&app));
}

// ---------- Desempenho ----------

/// Examina a máquina e recomenda um perfil. `webgl` é o nome da placa de
/// vídeo visto pela interface.
#[tauri::command]
async fn detect_hardware(webgl: Option<String>) -> Recommendation {
    // Ler o sistema leva alguns milissegundos: fora da thread da interface.
    tauri::async_runtime::spawn_blocking(move || perf::recommend(hardware::detect(webgl)))
        .await
        .expect("detecção de hardware falhou")
}

/// `None` quando o assistente inicial ainda não foi concluído.
#[tauri::command]
fn get_perf(st: State<AppState>) -> CmdResult<Option<PerfSettings>> {
    PerfSettings::load(&st.engine.db()).map_err(err)
}

#[tauri::command]
fn set_perf(app: AppHandle, st: State<AppState>, settings: PerfSettings) -> CmdResult<()> {
    if tracing::enabled!(target: "lumen::config", tracing::Level::DEBUG) {
        let before = PerfSettings::load(&st.engine.db()).ok().flatten().unwrap_or_default();
        tracing::debug!(target: "lumen::config", "desempenho: {}", debug::changes(&before, &settings));
    }
    settings.save(&st.engine.db()).map_err(err)?;
    // O telão e as outras janelas aplicam na hora.
    app.emit("perf", &settings).map_err(err)?;
    settings_changed(&app);
    Ok(())
}

// ---------- Início ----------

/// Músicas de exemplo da primeira vez: (título, tom, letra).
const DEMO_SONGS: &[(&str, &str, &str)] = &[
    (
        "Música de exemplo",
        "",
        "[Verso 1]\nEsta é uma letra de exemplo\npara você testar o Lumen\n\nCada linha em branco\ncria um novo slide\n\n\
         [Coro]\nAperte a seta para a direita\npara avançar o slide\n\nF1 esconde o texto\nF4 deixa a tela preta\n\n\
         [Final]\nEdite ou apague esta música\nquando quiser",
    ),
    (
        "Como escrever letras",
        "",
        "[Seções]\nEscreva o nome da seção entre colchetes\ncomo [Verso 1], [Coro] ou [Ponte]\n\n\
         [Slides]\nUma linha em branco\ncomeça um novo slide\n\nBlocos com mais de quatro linhas\nsão divididos sozinhos",
    ),
    (
        "Como escrever cifras",
        "D",
        "[Intro] D  G  A\n\n\
         [Acordes]\nD                 G\nEscreva os acordes na linha de cima\n     Bm            A\ne a letra logo embaixo\n\n\
         [No telão]\nD              G\nNo telão só aparece a letra\nEm               A\nos músicos veem a cifra\n\n\
         [Tom]\nD              G\nMude o tom na aba Acordes\n       Bm          A\nsem escrever tudo de novo\n\n\
         [Outro jeito]\n[D]Acordes entre col[G]chetes\n[A]no meio da letra também [D]valem",
    ),
];

fn seed(db: &Db) {
    if db.song_count().unwrap_or(1) > 0 {
        return;
    }
    for (title, key, lyrics) in DEMO_SONGS {
        let song = Song { title: (*title).into(), artist: "Lumen".into(), key: (*key).into(), lyrics: (*lyrics).into(), ..Default::default() };
        if let Err(e) = db.save_song(&song) {
            tracing::warn!("exemplo não criado: {e}");
        }
    }
}

/// Para câmeras e transmissão e fecha o programa.
/// Evento da rede → notificação.
fn net_notice(app: &AppHandle, engine: &Engine, ev: lumen_server::NetEvent) {
    use lumen_server::NetEvent::*;
    use notices::Level;
    let screen = |id: &str| {
        let outputs = lumen_core::stage::load_outputs(&engine.db()).unwrap_or_default();
        outputs.into_iter().find(|o| o.id == id).map(|o| o.name).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string())
    };
    // O celular no modo tela também entra por aqui (`register_screen` só cria ids `cel-…`).
    let from_phone = |id: &str| id.starts_with("cel-");
    let who = |name: &str| if name.trim().is_empty() { "Um celular".to_string() } else { format!("“{}”", name.trim()) };
    match ev {
        // Celular que conecta e sai aparece só na barra de status: no sino, enchia (pedido do usuário).
        DeviceIn { name, role } => crate::status::phone_in(&name, &role),
        DeviceOut { name, role } => crate::status::phone_out(&name, &role),
        ScreenIn { id } | ScreenOut { id } if from_phone(&id) => {}
        ScreenIn { id } => notices::arrived(app, &format!("tela:{id}"), Level::Ok, "screen", &format!("Tela “{}” conectou pela rede", screen(&id))),
        ScreenOut { id } => notices::left(app, &format!("tela:{id}"), Level::Info, "screen", &format!("Tela “{}” desconectou", screen(&id))),
        Paired { name } => notices::add(app, Level::Ok, "phone", &format!("Celular novo pareado: {}", who(&name)), "Está em Configurações › Controle remoto, onde dá para mudar a função dele.", true),
        PinRefused { name } => notices::add(app, Level::Warn, "phone", "PIN errado", &format!("{} tentou parear com o código errado.", who(&name)), true),
    }
}

/// Vídeo ou música direto do celular que parou de chegar: avisa e, se não voltar, tira do ar.
/// Só conta quando o que já tinha chegado acaba: o que chegou inteiro toca até o fim.
fn phone_video(app: &AppHandle, engine: &Engine, warned: &mut bool) {
    const WARN_MS: u64 = 6_000;
    const GIVE_UP_MS: u64 = 40_000;
    let now = lumen_core::engine::now_ms();
    let st = engine.snapshot();
    let Some(w) = lumen_core::remote::wait(now) else {
        *warned = false;
        return;
    };
    let waiting = |m: &Option<lumen_core::MediaRef>, pb: &lumen_core::Playback| {
        m.clone().filter(|m| pb.playing && pb.at_ms == w.at_ms && lumen_core::remote::is_remote(&m.file))
    };
    let (video, audio) = (waiting(&st.live_media, &st.playback), waiting(&st.live_audio, &st.audio_playback));
    let (m, what, gone, stop) = match (video, audio) {
        (Some(m), _) => (m, "vídeo", "do telão", lumen_core::Command::ClearMedia),
        (None, Some(m)) => (m, "música", "do ar", lumen_core::Command::StopAudio),
        (None, None) => {
            *warned = false;
            return;
        }
    };
    let (of, its) = if what == "vídeo" { ("O vídeo", "o vídeo") } else { ("A música", "a música") };
    let lasted = w.lasted_ms(now);
    if lasted > WARN_MS && !*warned {
        *warned = true;
        let body = format!("“{}” está no celular e parou de chegar. Veja se ele continua no Wi-Fi: quando voltar, {its} segue de onde parou.", m.name);
        notices::add(app, notices::Level::Warn, "phone", &format!("{of} do celular parou"), &body, true);
    }
    if lasted > GIVE_UP_MS && engine.apply(stop).is_ok() {
        *warned = false;
        let body = format!("O celular não respondeu mais. Projete “{}” de novo pelo app.", m.name);
        notices::add(app, notices::Level::Warn, "phone", &format!("{of} do celular saiu {gone}"), &body, true);
    }
}

pub(crate) fn quit(app: &AppHandle) {
    launcher_link::bye(app);
    main_window::save(app);
    capture::stop_all(app);
    browser::stop_all(app);
    tunnel::stop(app);
    // Os outros programas voltam para a saída e o volume que tinham.
    #[cfg(windows)]
    lumen_render::wasapi::stop();
    app.exit(0);
}

/// Decodificadores da NVIDIA no GStreamer (nvcodec). Na WebView eles mostram
/// um quadro velho a cada meio segundo: o vídeo parece voltar e engasga
/// (medido num notebook com Intel + NVIDIA, vídeo HEVC 1080×1920). Com eles
/// fora, o GStreamer usa o da Intel/AMD (VA-API) ou o por software, sem o
/// defeito. O telão nativo toca pela libmpv e não passa por aqui.
#[cfg(target_os = "linux")]
const NVIDIA_DECODERS: &[&str] = &[
    "nvh264dec", "nvh265dec", "nvh264sldec", "nvh265sldec", "nvav1dec", "nvvp8dec", "nvvp9dec",
    "nvmpegvideodec", "nvmpeg2videodec", "nvmpeg4videodec", "nvjpegdec",
];

/// `GST_PLUGIN_FEATURE_RANK` com os decodificadores da NVIDIA desligados. O que
/// a pessoa já tiver posto vem depois e vale mais.
#[cfg(target_os = "linux")]
fn gst_feature_rank(current: Option<String>) -> String {
    let ours = NVIDIA_DECODERS.iter().map(|d| format!("{d}:NONE")).collect::<Vec<_>>().join(",");
    match current.filter(|c| !c.trim().is_empty()) {
        Some(c) => format!("{ours},{c}"),
        None => ours,
    }
}

/// AppImage: o AppRun manda o GStreamer (vídeo e som dentro da tela) procurar
/// plugins só dentro do pacote. Pacote sem eles: sem plugin nenhum, o WebKit
/// cai ao tocar um vídeo (aconteceu). Aí ficam os do sistema, com a pasta dita
/// com todas as letras (o GStreamer calcula a pasta a partir de onde a própria
/// biblioteca está, que no AppImage é outra). E o cache dos plugins fica numa
/// pasta do Lumen, para um não apagar o do outro.
///
/// Pacote com os plugins: o testador de plugins (`gst-plugin-scanner`) tem que
/// ser o de dentro. Sem ele o GStreamer abre cada plugin dentro do processo da
/// tela, e um plugin que não se dá com o WebKit derruba a tela (aconteceu com o
/// Lumen instalado, cujo AppRun, sem `APPDIR`, apontava para `/usr/lib`).
#[cfg(target_os = "linux")]
fn gst_appimage_paths() {
    use std::path::{Path, PathBuf};
    let Ok(appdir) = std::env::var("APPDIR") else { return };
    for var in stray_vars(&appdir, |v| std::env::var(v).ok()) {
        std::env::remove_var(var);
    }
    let own = |rel: &str| {
        let p = Path::new(&appdir).join(rel);
        p.is_file().then(|| p.to_string_lossy().into_owned())
    };
    let helpers = [
        ("GST_PLUGIN_SCANNER_1_0", own("usr/lib/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner")),
        ("GST_PTP_HELPER_1_0", own("usr/lib/gstreamer1.0/gstreamer-1.0/gst-ptp-helper")),
    ];
    let plugins = Path::new(&appdir).join("usr/lib/gstreamer-1.0");
    let bundled = std::fs::read_dir(&plugins)
        .is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("libgst")));
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|c| c.join("lumen/gstreamer-registry.bin"));
    // Debian e Ubuntu, Fedora, Arch.
    let triple = format!("{}-linux-gnu", std::env::consts::ARCH);
    let exists = |p: &String| Path::new(p).exists();
    let system: Vec<String> = [format!("/usr/lib/{triple}/gstreamer-1.0"), "/usr/lib64/gstreamer-1.0".into(), "/usr/lib/gstreamer-1.0".into()]
        .into_iter()
        .filter(exists)
        .collect();
    let scanner = [
        format!("/usr/lib/{triple}/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner"),
        "/usr/libexec/gstreamer-1.0/gst-plugin-scanner".into(),
        "/usr/lib/gstreamer-1.0/gst-plugin-scanner".into(),
    ]
    .into_iter()
    .find(exists);
    let system = SystemGst { plugins: system, scanner };
    let bundled = bundled.then_some(&helpers[..]);
    for (var, value) in gst_env(&appdir, bundled, |v| std::env::var(v).ok(), cache, &system) {
        match value {
            Some(v) => std::env::set_var(var, v),
            None => std::env::remove_var(var),
        }
    }
}

/// Os plugins do GStreamer do sistema (pastas que existem).
#[cfg(any(target_os = "linux", test))]
struct SystemGst {
    plugins: Vec<String>,
    scanner: Option<String>,
}

/// O caminho fica dentro da pasta do pacote (`/x/programa.anterior` não fica
/// dentro de `/x/programa`).
#[cfg(any(target_os = "linux", test))]
fn inside(path: &str, appdir: &str) -> bool {
    std::path::Path::new(path).starts_with(appdir)
}

/// Variáveis que o AppRun põe para coisas que o pacote não leva (Python, Perl,
/// Qt). Elas passariam aos programas que o Lumen abre (o LibreOffice usa o
/// Python do sistema) e a qualquer biblioteca que carregue um Python embutido.
#[cfg(any(target_os = "linux", test))]
fn stray_vars(appdir: &str, get: impl Fn(&str) -> Option<String>) -> Vec<&'static str> {
    ["PYTHONHOME", "PYTHONPATH", "PERLLIB", "QT_PLUGIN_PATH"]
        .into_iter()
        .filter(|v| get(v).is_some_and(|value| value.split(':').filter(|p| !p.is_empty()).all(|p| inside(p, appdir))))
        .collect()
}

/// O que mudar nas variáveis do GStreamer (`None` = tirar a variável).
/// `bundled`: o pacote leva os plugins; vem com os programas de apoio de dentro
/// (variável, caminho se existir).
#[cfg(any(target_os = "linux", test))]
fn gst_env(
    appdir: &str,
    bundled: Option<&[(&'static str, Option<String>)]>,
    get: impl Fn(&str) -> Option<String>,
    cache: Option<std::path::PathBuf>,
    system: &SystemGst,
) -> Vec<(&'static str, Option<String>)> {
    let mut out = Vec::new();
    let split = |var: &str, keep_inside: bool| -> Vec<String> {
        get(var)
            .unwrap_or_default()
            .split(':')
            .filter(|p| !p.is_empty() && inside(p, appdir) == keep_inside)
            .map(str::to_string)
            .collect()
    };
    if let Some(helpers) = bundled {
        // Só os plugins de dentro: os do sistema são de outra versão do GStreamer.
        for var in ["GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_SYSTEM_PATH_1_0", "GST_PLUGIN_PATH", "GST_PLUGIN_PATH_1_0"] {
            if split(var, false).is_empty() {
                continue;
            }
            let ours = split(var, true);
            out.push((var, (!ours.is_empty()).then(|| ours.join(":"))));
        }
        for (var, path) in helpers {
            if get(var) != *path {
                out.push((var, path.clone()));
            }
        }
    } else {
        let outside = |var: &str| split(var, false);
        // O da pessoa (fora do pacote) primeiro, depois o do sistema.
        let mut paths = outside("GST_PLUGIN_SYSTEM_PATH_1_0");
        paths.extend(system.plugins.iter().filter(|p| !paths.contains(p)).cloned().collect::<Vec<_>>());
        out.push(("GST_PLUGIN_SYSTEM_PATH_1_0", (!paths.is_empty()).then(|| paths.join(":"))));
        for var in ["GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_PATH", "GST_PLUGIN_PATH_1_0"] {
            if get(var).is_some() {
                let rest = outside(var);
                out.push((var, (!rest.is_empty()).then(|| rest.join(":"))));
            }
        }
        if get("GST_PLUGIN_SCANNER_1_0").is_none_or(|p| p.starts_with(appdir)) {
            out.push(("GST_PLUGIN_SCANNER_1_0", system.scanner.clone()));
        }
        if get("GST_PLUGIN_SCANNER").is_some_and(|p| p.starts_with(appdir)) {
            out.push(("GST_PLUGIN_SCANNER", None));
        }
    }
    if get("GST_REGISTRY").is_none() && get("GST_REGISTRY_1_0").is_none() {
        if let Some(c) = cache {
            if let Some(dir) = c.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            out.push(("GST_REGISTRY_1_0", Some(c.to_string_lossy().into_owned())));
        }
    }
    out
}

fn main() {
    // O launcher (se veio junto) abre o Lumen e reabre se ele cair.
    #[cfg(any(target_os = "linux", windows))]
    launch::hand_off();
    #[cfg(windows)]
    let together = job::close_together();
    // O sistema de som não guarda nem devolve o mudo e o volume do Lumen (antes de abrir threads).
    lumen_render::sound::own_volume();
    // Linux sem placa de vídeo: a WebView fica com tela branca se tentar usar
    // aceleração. Desliga antes de abrir qualquer janela.
    #[cfg(target_os = "linux")]
    if !hardware::has_render_node() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    }
    #[cfg(target_os = "linux")]
    std::env::set_var("GST_PLUGIN_FEATURE_RANK", gst_feature_rank(std::env::var("GST_PLUGIN_FEATURE_RANK").ok()));
    #[cfg(target_os = "linux")]
    gst_appimage_paths();

    config::init_logging();
    #[cfg(windows)]
    if let Err(e) = together {
        tracing::warn!("os programas que o Lumen abre podem ficar abertos se ele cair: {e}");
    }

    tauri::Builder::default()
        // Só um Lumen aberto por vez: abrir de novo só traz a janela para frente.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            config::open_log_file(app.handle());
            std::fs::create_dir_all(&dir)?;
            config::apply_pending_restore(&dir);
            #[cfg(windows)]
            lumen_render::wasapi::set_memory(dir.join("som-dos-programas.json"));
            app.manage(notices::Notices::default());
            app.manage(suggest::Suggestions::default());
            notices::init(app.handle(), &dir);
            app.manage(webview_guard::Guard::default());
            webview_guard::start(app.handle());
            app.manage(launcher_link::Link::default());
            launcher_link::connect(app.handle());
            let db = Db::open(&dir.join("lumen.db"))?;
            seed(&db);
            let general = GeneralSettings::load(&db).unwrap_or_default();
            config::apply_log(&general);
            config::set_interface(general.network.interface.clone());
            let theme = general.theme;
            // A janela do operador começa escondida, já com o tamanho da última
            // vez; aparece quando a interface carregar (janelinha de abertura
            // enquanto isso).
            app.manage(main_window::MainWindow::default());
            main_window::restore(app.handle(), theme);
            awake::apply(app.handle(), &general);
            let engine = Engine::new(db);
            // Dia novo: o que entrou na hora sai da ordem do culto (o montado fica).
            engine.new_day(&chrono::Local::now().format("%Y-%m-%d").to_string());
            // Reaberto pelo launcher depois de uma queda: volta o que estava no ar (texto, mídia e
            // música no ponto em que estavam, cenas, interativo, aviso). Aberto normalmente: limpo.
            match std::env::var(launch::ENV_RECOVER).ok().and_then(|v| v.parse::<u64>().ok()) {
                Some(ms) if engine.recover(ms) => {
                    tracing::info!("depois da queda, voltou o que estava no ar");
                    notices::add(
                        app.handle(),
                        notices::Level::Ok,
                        "crash",
                        "O que estava no ar voltou",
                        "Texto, vídeo e música voltaram do ponto em que estavam. A câmera volta quando reconectar.",
                        false,
                    );
                }
                _ => engine.save_on_air(),
            }
            app.manage(AppState { engine: engine.clone(), server: Mutex::new(None) });
            app.manage(screens::SysState::default());
            app.manage(capture::Captures::default());
            app.manage(convert::Conversions::default());
            app.manage(browser::Browsers::default());
            browser::start(app.handle());
            app.manage(tunnel::Tunnel::default());
            app.manage(native::Native::default());
            native::forward_states(app.handle());
            app.manage(sound::Sound::default());
            app.manage(preview::Preview::default());
            sound::start(app.handle());
            tray::create(app.handle());

            // Repassa cada mudança de estado para todas as janelas.
            let handle = app.handle().clone();
            let mut rx = engine.subscribe();
            tauri::async_runtime::spawn(async move {
                while rx.changed().await.is_ok() {
                    let state = rx.borrow_and_update().clone();
                    if let Err(e) = handle.emit("state", &state) {
                        tracing::warn!("evento de estado falhou: {e}");
                    }
                }
            });

            // Automações do relógio (contagem que zerou sai sozinha, automático do quiz): Engine::tick.
            let ticker = engine.clone();
            let handle = app.handle().clone();
            let mut warned = false;
            std::thread::Builder::new()
                .name("relogio".into())
                .spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(lumen_core::engine::TICK_MS));
                    phone_video(&handle, &ticker, &mut warned);
                    if ticker.tick(lumen_core::engine::now_ms()) {
                        tracing::debug!(target: "lumen::comando", "a contagem zerou e saiu do telão sozinha");
                    }
                })
                .ok();

            // Vigia de monitores: abre os telões ao iniciar e quando o projetor é ligado; fecha
            // quando ele sai (monitors.rs).
            monitors::start(app.handle());

            // Telas para abrir ao iniciar, pelos ids (computador dedicado ao
            // telão, testes): LUMEN_OPEN_SCREENS=main,retorno
            if let Ok(ids) = std::env::var("LUMEN_OPEN_SCREENS") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(800));
                    for id in ids.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                        if let Err(e) = screens::open_screen(handle.clone(), id.to_string()) {
                            tracing::warn!("abrir a tela {id}: {e}");
                        }
                    }
                });
            }

            // Servidor de rede para app Android, navegador e telas Wi-Fi.
            tauri::async_runtime::spawn(restart_server(app.handle().clone()));
            config::start_housekeeping(app.handle());
            convert::start(app.handle());
            midi::start(app.handle());
            suggest::start(app.handle());

            // Bíblias livres que vêm com o Lumen: instala na primeira vez, sem
            // atrasar a abertura da janela.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let engine = handle.state::<AppState>().engine.clone();
                let mut db = engine.db();
                match lumen_core::builtin::install_missing(&mut db) {
                    Ok(v) if !v.is_empty() => {
                        drop(db);
                        tracing::info!("Bíblias instaladas: {}", v.join(", "));
                        let _ = handle.emit("bibles", ());
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!("Bíblias embutidas: {e}"),
                }
            });
            Ok(())
        })
        // Página que cai ou trava abre de novo sozinha (webview_guard.rs).
        .on_page_load(|webview, _| webview_guard::attach(webview))
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                webview_guard::forget(window.app_handle(), window.label());
            }
            // Fechar a janela do operador fecha o programa inteiro, ou só a
            // esconde se a pessoa escolheu continuar na bandeja (Configurações ›
            // Geral) e o ícone da bandeja apareceu.
            if window.label() == "main" {
                if let tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) = event {
                    main_window::changed(window.app_handle());
                }
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let app = window.app_handle();
                    main_window::save(app);
                    let to_tray =
                        GeneralSettings::load(&app.state::<AppState>().engine.db()).is_ok_and(|g| g.close_to_tray) && tray::visible(app);
                    if to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        quit(app);
                    }
                }
            }
            // Avisa o operador quando uma tela fecha (para atualizar a lista).
            if window.label().starts_with("output") {
                if let tauri::WindowEvent::Destroyed = event {
                    let _ = window.app_handle().emit("screens", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            webview_guard::ui_recovery,
            webview_guard::ui_alive,
            get_state,
            apply,
            search_songs,
            get_song,
            save_song,
            delete_song,
            bible_versions,
            bible_books,
            bible_lookup,
            import_bible,
            delete_bible,
            media::media_folder,
            media::media_extensions,
            media::list_media,
            media::import_media,
            media::builtin_background,
            media::set_media_info,
            media::save_media_thumb,
            media::black_video_thumbs,
            notices::notices_list,
            notices::notices_read,
            notices::notices_clear,
            notices::notice_add,
            suggest::suggestions_list,
            phone_cam::phone_list,
            phone_cam::phone_control,
            suggest::suggestion_dismiss,
            launcher_link::launcher_info,
            launcher_link::launcher_install,
            launcher_link::launcher_switch,
            launcher_link::launcher_decline,
            launcher_link::launcher_uninstall,
            launcher_link::launcher_check,
            launcher_link::launcher_download,
            launcher_link::launcher_skip,
            launcher_link::launcher_restart,
            launcher_link::launcher_auto,
            main_window::splash_step,
            main_window::splash_state,
            main_window::app_ready,
            media::rename_media,
            media::set_media_flags,
            media::set_media_volume,
            preview::preview_open,
            preview::preview_control,
            preview::preview_frame,
            preview::preview_close,
            media::delete_media,
            convert::conversions,
            convert::convert_media,
            convert::cancel_conversion,
            convert::restore_original,
            convert::delete_original,
            monitors,
            open_output,
            close_output,
            screens::get_outputs,
            screens::set_outputs,
            screens::open_screens,
            screens::open_screen,
            screens::close_screen,
            screens::identify_monitors,
            screens::system_stats,
            status::status_info,
            server_info,
            get_pairing,
            new_pin,
            set_pairing_required,
            remove_device,
            screens::network_info,
            screens::server_port,
            screens::android_app,
            capture::local_cameras,
            capture::set_local_camera,
            capture::waiting_sources,
            capture::forget_source,
            screencap::screen_sources,
            screencap::set_screen_source,
            screencap::screen_thumb,
            browser::browser_list,
            browser::browser_save,
            browser::browser_remove,
            browser::browser_set_on,
            browser::browser_control,
            browser::browser_audio,
            browser::browser_input,
            browser::browser_edit,
            detect_hardware,
            get_perf,
            set_perf,
            get_general,
            set_general,
            present::import_presentation,
            present::save_presentation,
            present::discard_presentation,
            present::list_presentations,
            present::rename_presentation,
            present::delete_presentation,
            present::quiz_link,
            tunnel::quiz_tunnel,
            tunnel::quiz_tunnel_status,
            config::open_logs_folder,
            config::open_media_folder,
            config::save_text,
            config::network_interfaces,
            config::set_device_role,
            config::backup_info,
            config::backup_now,
            config::restore_backup,
            midi::midi_devices,
            autostart::autostart_enabled,
            autostart::set_autostart,
            tray::tray_visible,
            sound::sound_info,
            sound::sound_test,
            sound::sound_levels,
            sound::sound_programs,
            debug::ui_log,
            debug::bug_report,
            debug::open_reports_folder,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Lumen");
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(target_os = "linux")]
    fn nvidia_decoders_are_off_but_the_user_wins() {
        let r = super::gst_feature_rank(None);
        assert!(r.starts_with("nvh264dec:NONE,nvh265dec:NONE"));
        assert!(!r.ends_with(','));
        let r = super::gst_feature_rank(Some("nvh265dec:MAX".into()));
        assert!(r.ends_with(",nvh265dec:MAX"), "o da pessoa vem por último e vale mais");
        assert_eq!(super::gst_feature_rank(Some(" ".into())), super::gst_feature_rank(None));
    }

    #[test]
    fn appimage_without_gstreamer_plugins_uses_the_system_ones() {
        // Como o AppRun deixa as variáveis (visto no Lumen que caiu ao tocar um vídeo).
        let vars = |v: &str| match v {
            "GST_PLUGIN_SYSTEM_PATH" => Some("/tmp/.mount_Lumen.X/usr/lib/gstreamer:".to_string()),
            "GST_PLUGIN_SYSTEM_PATH_1_0" => Some("/tmp/.mount_Lumen.X/usr/lib/gstreamer-1.0:/opt/gst".to_string()),
            "GST_PLUGIN_SCANNER_1_0" => Some("/tmp/.mount_Lumen.X/usr/lib/gst-plugin-scanner".to_string()),
            _ => None,
        };
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("lumen/gstreamer-registry.bin");
        let system = super::SystemGst {
            plugins: vec!["/usr/lib/x86_64-linux-gnu/gstreamer-1.0".into()],
            scanner: Some("/usr/lib/x86_64-linux-gnu/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner".into()),
        };
        let out = super::gst_env("/tmp/.mount_Lumen.X", None, vars, Some(cache.clone()), &system);
        assert!(out.contains(&("GST_PLUGIN_SYSTEM_PATH", None)), "sem nada além do pacote: a variável sai");
        assert!(out.contains(&("GST_PLUGIN_SYSTEM_PATH_1_0", Some("/opt/gst:/usr/lib/x86_64-linux-gnu/gstreamer-1.0".into()))));
        assert!(out.contains(&("GST_PLUGIN_SCANNER_1_0", system.scanner.clone())));
        assert!(out.contains(&("GST_REGISTRY_1_0", Some(cache.to_string_lossy().into_owned()))));
        assert!(cache.parent().unwrap().is_dir());

        // Cache escolhido pela pessoa: fica o dela.
        let theirs = |v: &str| (v == "GST_REGISTRY").then(|| "/x".to_string());
        assert!(super::gst_env("/a", Some(&[]), theirs, Some(cache), &system).is_empty());
    }

    #[test]
    fn installed_package_uses_its_own_plugin_scanner() {
        // Como o Lumen instalado abriu (AppRun sem APPDIR na hora dos ganchos):
        // o vídeo derrubava o telão.
        let app = "/home/m/.local/share/lumen/programa";
        let vars = |v: &str| match v {
            "GST_PLUGIN_SYSTEM_PATH_1_0" => Some(format!("{app}/usr/lib/gstreamer-1.0:")),
            "GST_PLUGIN_PATH_1_0" => Some("/usr/lib/gstreamer-1.0".to_string()),
            "GST_PLUGIN_SCANNER_1_0" => Some("/usr/lib/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner".to_string()),
            "GST_PTP_HELPER_1_0" => Some("/usr/lib/gstreamer1.0/gstreamer-1.0/gst-ptp-helper".to_string()),
            "GST_REGISTRY_1_0" => Some("/r".to_string()),
            _ => None,
        };
        let scanner = format!("{app}/usr/lib/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner");
        let helpers = [("GST_PLUGIN_SCANNER_1_0", Some(scanner.clone())), ("GST_PTP_HELPER_1_0", None)];
        let system = super::SystemGst { plugins: vec![], scanner: None };
        let mut out = super::gst_env(app, Some(&helpers), vars, None, &system);
        out.sort();
        assert_eq!(
            out,
            vec![("GST_PLUGIN_PATH_1_0", None), ("GST_PLUGIN_SCANNER_1_0", Some(scanner)), ("GST_PTP_HELPER_1_0", None)]
        );
        // Tudo certo (AppImage aberto direto): nada muda.
        let fine = |v: &str| match v {
            "GST_PLUGIN_SYSTEM_PATH_1_0" | "GST_PLUGIN_PATH_1_0" => Some(format!("{app}/usr/lib/gstreamer-1.0")),
            "GST_REGISTRY_1_0" => Some("/r".to_string()),
            v => helpers.iter().find(|(h, _)| *h == v).and_then(|(_, p)| p.clone()),
        };
        assert!(super::gst_env(app, Some(&helpers), fine, None, &system).is_empty());
    }

    #[test]
    fn python_vars_of_the_package_do_not_leak() {
        let app = "/p/programa";
        let vars = |v: &str| match v {
            "PYTHONHOME" => Some(format!("{app}/usr/")),
            "PYTHONPATH" => Some(format!("{app}/usr/share/pyshared/:")),
            "PERLLIB" => Some(format!("{app}/usr/share/perl5/:/home/m/perl")),
            "QT_PLUGIN_PATH" => Some("/p/programa.anterior/usr/lib/qt5/plugins".to_string()),
            _ => None,
        };
        // O da pessoa (fora do pacote) fica.
        assert_eq!(super::stray_vars(app, vars), vec!["PYTHONHOME", "PYTHONPATH"]);
    }
}
