//! Várias saídas: telão principal, retorno do pregador, retorno técnico...
//! Cada uma é uma janela própria (`output` para o telão principal e
//! `output-<id>` para as outras) que observa o mesmo estado.

use lumen_core::perf::PerfSettings;
use lumen_core::stage::{self, OutputConfig};
use lumen_core::GeneralSettings;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Monitor, State, WebviewUrl, WebviewWindowBuilder};

use crate::{err, AppState, CmdResult};

pub fn label_for(id: &str) -> String {
    if id == "main" {
        "output".into()
    } else {
        format!("output-{id}")
    }
}

fn id_from_label(label: &str) -> Option<String> {
    match label {
        "output" => Some("main".into()),
        l => l.strip_prefix("output-").map(str::to_string),
    }
}

/// Abre (ou move) uma janela de saída em tela cheia no monitor escolhido.
/// Sem monitor, ou se for o monitor onde está o operador (tela cheia ali
/// cobriria o operador e prenderia o usuário), abre numa janela comum.
/// Devolve `true` quando ficou em tela cheia.
pub fn open_window(app: &AppHandle, label: &str, route: &str, title: &str, target: Option<Monitor>) -> CmdResult<bool> {
    let target = not_operator(app, target);
    let window = match app.get_webview_window(label) {
        Some(w) => w,
        // Nasce escondida e só aparece no fim, já no monitor dela: visível, ela piscava no canto
        // da tela do operador antes de ir para o projetor.
        None => WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("index.html#{route}").into()))
            .title(title)
            .inner_size(960.0, 540.0)
            .visible(false)
            .background_color(tauri::window::Color(0, 0, 0, 255))
            .build()
            .map_err(err)?,
    };
    let fullscreen = target.is_some();
    match target {
        Some(m) => {
            window.set_fullscreen(false).map_err(err)?;
            window.set_decorations(false).map_err(err)?;
            window.set_position(*m.position()).map_err(err)?;
            window.set_fullscreen(true).map_err(err)?;
        }
        None => {
            window.set_fullscreen(false).map_err(err)?;
            window.set_decorations(true).map_err(err)?;
            window.set_size(tauri::LogicalSize::new(960.0, 540.0)).map_err(err)?;
        }
    }
    window.show().map_err(err)?;
    window.set_focus().ok();
    let _ = app.emit("screens", ());
    Ok(fullscreen)
}

/// O monitor do operador não serve: tela cheia ali o cobriria.
fn not_operator(app: &AppHandle, target: Option<Monitor>) -> Option<Monitor> {
    if let (Some(m), Some(main)) = (&target, app.get_webview_window("main")) {
        if let Ok(Some(op)) = main.current_monitor() {
            if op.position() == m.position() && op.size() == m.size() {
                return None;
            }
        }
    }
    target
}

/// Abre a saída: telão de apresentação (com ou sem cenas) no renderizador nativo
/// (wgpu + libmpv), nunca na versão web; retornos na versão web.
pub fn show(app: &AppHandle, cfg: &OutputConfig, target: Option<Monitor>) -> CmdResult<bool> {
    let label = label_for(&cfg.id);
    let title = format!("Lumen — {}", cfg.name);
    tracing::debug!(
        target: "lumen::telao",
        "abrindo “{}” ({}) em {} · nativo: {}",
        cfg.name,
        cfg.id,
        target.as_ref().and_then(|m| m.name().cloned()).unwrap_or_else(|| "janela comum".into()),
        crate::native::wants_native(cfg)
    );
    if crate::native::wants_native(cfg) {
        let target = not_operator(app, target.clone()).map(|m| crate::native::Target {
            name: m.name().cloned(),
            position: (m.position().x, m.position().y),
        });
        match crate::native::open(app, cfg, &title, target) {
            Ok(full) => {
                // Estava na versão web: fecha aquela janela.
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.close();
                }
                return Ok(full);
            }
            Err(e) => {
                tracing::warn!("o telão “{}” não abriu: {e}", cfg.name);
                crate::notices::add(
                    app,
                    crate::notices::Level::Error,
                    "screen",
                    &format!("Tela “{}” não abriu", cfg.name),
                    &format!("A placa de vídeo não conseguiu desenhar o telão: {e}"),
                    true,
                );
                return Err(format!("O telão não abriu: {e}"));
            }
        }
    }
    app.state::<crate::native::Native>().close(&cfg.id);
    let route = if cfg.id == "main" { "/output".to_string() } else { format!("/output/{}", cfg.id) };
    open_window(app, &label, &route, &title, target)
}

fn monitor_named(app: &AppHandle, name: Option<&str>) -> CmdResult<Option<Monitor>> {
    let Some(name) = name else { return Ok(None) };
    Ok(app
        .available_monitors()
        .map_err(err)?
        .into_iter()
        .enumerate()
        .find(|(i, m)| m.name().cloned().unwrap_or_else(|| format!("Tela {}", i + 1)) == name)
        .map(|(_, m)| m))
}

pub(crate) fn outputs(st: &AppState) -> Vec<OutputConfig> {
    let db = st.engine.db();
    let mut list = stage::load_outputs(&db).unwrap_or_else(|_| vec![OutputConfig::default()]);
    // O telão principal continua usando o monitor das configurações gerais.
    let g = GeneralSettings::load(&db).unwrap_or_default();
    list[0].monitor = g.output_monitor;
    list[0].auto_open = g.auto_open_output;
    list
}

#[tauri::command]
pub fn get_outputs(st: State<AppState>) -> Vec<OutputConfig> {
    outputs(&st)
}

#[tauri::command]
pub fn set_outputs(app: AppHandle, list: Vec<OutputConfig>) -> CmdResult<Vec<OutputConfig>> {
    let st = app.state::<AppState>();
    let before = outputs(&st);
    tracing::debug!(target: "lumen::config", "telões: {}", crate::debug::changes(&before, &list));
    {
        let db = st.engine.db();
        stage::save_outputs(&db, &list).map_err(err)?;
        if let Some(main) = list.iter().find(|o| o.id == "main") {
            let mut g = GeneralSettings::load(&db).unwrap_or_default();
            if g.output_monitor != main.monitor || g.auto_open_output != main.auto_open {
                g.output_monitor = main.monitor.clone();
                g.auto_open_output = main.auto_open;
                g.save(&db).map_err(err)?;
                let _ = app.emit("general", &g);
            }
        }
    }
    // Saída apagada: fecha a janela dela.
    for old in before.iter().filter(|o| !list.iter().any(|n| n.id == o.id)) {
        if let Some(w) = app.get_webview_window(&label_for(&old.id)) {
            let _ = w.close();
        }
        app.state::<crate::native::Native>().close(&old.id);
    }
    let now = outputs(&st);
    app.emit("outputs", &now).map_err(err)?;
    crate::settings_changed(&app);
    Ok(now)
}

#[derive(Serialize)]
pub struct NetworkInfo {
    /// Servidor de rede ligado (Configurações › Controle remoto).
    running: bool,
    /// Endereço para digitar no navegador da TV, ex.: http://192.168.0.10:7070
    base_url: Option<String>,
    /// Telas pela rede conectadas agora: id → quantos aparelhos.
    connected: std::collections::HashMap<String, usize>,
    /// Celulares recebendo o telão em vídeo: por onde e em que tamanho.
    links: std::collections::HashMap<String, lumen_server::ScreenLink>,
    /// QR code (SVG) de cada tela pela rede, para abrir pelo celular.
    qr: std::collections::HashMap<String, String>,
}

/// Porta do servidor de rede neste computador (as janelas usam para mostrar
/// a câmera do celular). `None` com o controle pelo celular desligado.
#[tauri::command]
pub fn server_port(st: State<AppState>) -> Option<u16> {
    st.server.lock().ok().as_deref().and_then(|s| s.as_ref()).map(|h| h.addr.port())
}

/// Endereços e situação das telas pela rede.
#[tauri::command]
pub fn network_info(st: State<AppState>) -> NetworkInfo {
    let (port, connected, links) = match st.server.lock().ok().as_deref().and_then(|s| s.as_ref()).filter(|h| !h.addr.ip().is_loopback()) {
        Some(h) => (Some(h.addr.port()), h.connected(), h.screen_links()),
        None => Default::default(),
    };
    let base_url = port.and_then(|p| crate::local_ip().map(|ip| format!("http://{ip}:{p}")));
    let mut qr = std::collections::HashMap::new();
    if let Some(base) = &base_url {
        for o in outputs(&st).iter().filter(|o| o.network) {
            if let Some(svg) = qr_svg(&screen_url(base, &o.id)) {
                qr.insert(o.id.clone(), svg);
            }
        }
    }
    NetworkInfo { running: port.is_some(), base_url, connected, links, qr }
}

pub fn qr_svg(text: &str) -> Option<String> {
    let code = qrcode::QrCode::new(text).ok()?;
    Some(code.render::<qrcode::render::svg::Color>().min_dimensions(160, 160).quiet_zone(true).build())
}

/// Pastas onde pode estar o APK do app Android, da mais oficial para a de
/// desenvolvimento. Vale a de versão maior.
pub fn android_dir(app: &AppHandle) -> Option<std::path::PathBuf> {
    let mut dirs = vec![];
    if let Ok(r) = app.path().resource_dir() {
        dirs.push(r.join("android"));
    }
    // Atualização colocada à mão (ex.: APK novo recebido sem atualizar o programa).
    if let Ok(d) = app.path().app_data_dir() {
        dirs.push(d.join("android"));
    }
    if cfg!(debug_assertions) {
        let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../android/app/build/outputs/apk");
        dirs.push(out.join("release"));
        dirs.push(out.join("debug"));
    }
    dirs.into_iter()
        .filter_map(|d| lumen_server::android_release(&d).map(|r| (r.version_code, d)))
        .max_by_key(|(v, _)| *v)
        .map(|(_, d)| d)
}

#[derive(Serialize)]
pub struct AndroidApp {
    version_name: String,
    version_code: u64,
    size: u64,
    /// Página de instalação (`None` com o servidor desligado).
    url: Option<String>,
    qr: Option<String>,
}

/// O app Android que este computador distribui (para instalar pelo QR).
#[tauri::command]
pub fn android_app(app: AppHandle, st: State<AppState>) -> Option<AndroidApp> {
    let r = lumen_server::android_release(&android_dir(&app)?)?;
    let port = st.server.lock().ok().as_deref().and_then(|s| s.as_ref()).filter(|h| !h.addr.ip().is_loopback()).map(|h| h.addr.port());
    let url = port.and_then(|p| crate::local_ip().map(|ip| format!("http://{ip}:{p}/app")));
    let qr = url.as_deref().and_then(qr_svg);
    Some(AndroidApp { version_name: r.version_name, version_code: r.version_code, size: r.size, url, qr })
}

/// Endereço de uma tela pela rede.
pub fn screen_url(base: &str, id: &str) -> String {
    format!("{base}/#/output/{id}")
}

/// Ids das saídas com janela aberta.
#[tauri::command]
pub fn open_screens(app: AppHandle) -> Vec<String> {
    let mut ids: Vec<String> = app.webview_windows().keys().filter_map(|l| id_from_label(l)).collect();
    for id in app.state::<crate::native::Native>().ids() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

#[tauri::command]
pub fn open_screen(app: AppHandle, id: String) -> CmdResult<bool> {
    let st = app.state::<AppState>();
    let cfg = outputs(&st).into_iter().find(|o| o.id == id).ok_or("saída não encontrada")?;
    let label = label_for(&id);
    if app.get_webview_window(&label).is_none() && !app.state::<crate::native::Native>().is_open(&id) {
        let max = PerfSettings::load(&st.engine.db()).ok().flatten().map(|p| p.max_outputs).unwrap_or(8);
        if open_screens(app.clone()).len() >= usize::from(max.max(1)) {
            return Err(format!(
                "O modo de desempenho permite {max} tela(s) abertas ao mesmo tempo. Feche uma ou aumente em Configurações › Desempenho."
            ));
        }
    }
    let target = monitor_named(&app, cfg.monitor.as_deref())?;
    show(&app, &cfg, target)
}

#[tauri::command]
pub fn close_screen(app: AppHandle, id: String) -> CmdResult<()> {
    app.state::<crate::native::Native>().close(&id);
    if let Some(w) = app.get_webview_window(&label_for(&id)) {
        w.close().map_err(err)?;
    }
    Ok(())
}

/// Mostra um número grande em cada monitor por alguns segundos.
#[tauri::command]
pub fn identify_monitors(app: AppHandle) -> CmdResult<()> {
    for (i, m) in app.available_monitors().map_err(err)?.into_iter().enumerate() {
        let label = format!("identify-{i}");
        if app.get_webview_window(&label).is_some() {
            continue;
        }
        let scale = m.scale_factor();
        let (w, h) = (420.0, 260.0);
        let pos = m.position().to_logical::<f64>(scale);
        let size = m.size().to_logical::<f64>(scale);
        let name = m.name().cloned().unwrap_or_default();
        let route = format!("/identify/{}?name={}", i + 1, urlencode(&name));
        let win = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(format!("index.html#{route}").into()))
            .title("Lumen — Identificar")
            .inner_size(w, h)
            .position(pos.x + (size.width - w) / 2.0, pos.y + (size.height - h) / 2.0)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .background_color(tauri::window::Color(0, 0, 0, 255))
            .build()
            .map_err(err)?;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let _ = win.close();
        });
    }
    Ok(())
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// ---------- Sistema (retorno técnico) ----------

pub struct SysState(pub Mutex<sysinfo::System>);

impl Default for SysState {
    fn default() -> Self {
        Self(Mutex::new(sysinfo::System::new()))
    }
}

#[derive(Serialize)]
pub struct SystemStats {
    /// Uso total de processador, %.
    cpu: f32,
    /// Memória usada pelo Lumen (todas as janelas), MB.
    app_ram_mb: u64,
    ram_used_pct: f32,
    /// Espaço livre no disco onde ficam os dados do Lumen, GB.
    disk_free_gb: f64,
    disk_free_pct: f32,
    /// Temperatura do processador, se o sistema informar.
    cpu_temp_c: Option<f32>,
    /// Bateria do notebook (`None` = sem bateria).
    battery: Option<crate::battery::Battery>,
}

/// Espaço livre e total, em bytes, do disco onde o Lumen guarda os dados.
pub fn disk_space(app: &AppHandle) -> Option<(u64, u64)> {
    let dir = app.path().app_data_dir().ok();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    dir.as_ref()
        .and_then(|d| disks.list().iter().filter(|k| d.starts_with(k.mount_point())).max_by_key(|k| k.mount_point().as_os_str().len()))
        .or_else(|| disks.list().first())
        .map(|d| (d.available_space(), d.total_space()))
}

#[tauri::command]
pub fn system_stats(app: AppHandle, sys: State<SysState>) -> SystemStats {
    stats(&app, &sys)
}

pub fn stats(app: &AppHandle, sys: &SysState) -> SystemStats {
    use sysinfo::{Components, ProcessRefreshKind, ProcessesToUpdate};
    let mut s = sys.0.lock().unwrap_or_else(|e| e.into_inner());
    s.refresh_cpu_usage();
    s.refresh_memory();
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory());

    // O Lumen e os processos da WebView que ele abriu.
    let me = sysinfo::get_current_pid().ok();
    let app_ram: u64 = s
        .processes()
        .values()
        .filter(|p| Some(p.pid()) == me || (me.is_some() && p.parent() == me))
        .map(|p| p.memory())
        .sum();

    let (free, total) = disk_space(app).unwrap_or((0, 0));

    let comps = Components::new_with_refreshed_list();
    let temp = comps
        .list()
        .iter()
        .filter(|c| {
            let l = c.label().to_lowercase();
            l.contains("package") || l.contains("tctl") || l.contains("tdie") || l.contains("coretemp") || l.contains("k10temp") || l.contains("cpu")
        })
        .filter_map(|c| c.temperature())
        .filter(|t| t.is_finite() && *t > 0.0)
        .fold(None, |a: Option<f32>, t| Some(a.map_or(t, |a| a.max(t))));

    SystemStats {
        cpu: s.global_cpu_usage(),
        app_ram_mb: app_ram / (1024 * 1024),
        ram_used_pct: if s.total_memory() > 0 { s.used_memory() as f32 * 100.0 / s.total_memory() as f32 } else { 0.0 },
        disk_free_gb: free as f64 / 1e9,
        disk_free_pct: if total > 0 { free as f32 * 100.0 / total as f32 } else { 0.0 },
        cpu_temp_c: temp,
        battery: crate::battery::read(),
    }
}
