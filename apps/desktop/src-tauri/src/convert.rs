//! Converter vídeos pesados (AV1 e outros que a placa de vídeo não ajuda a tocar) para H.264, com
//! o ffmpeg. Botão "Converter" na Mídia, ou sozinho ao importar (Configurações › Vídeos e
//! imagens, desligado por padrão).
//!
//! Um vídeo por vez, com prioridade baixa: o telão vem antes. O convertido entra no lugar (mesmo
//! nome, culto e papel de parede) e o original fica guardado (`MediaItem::original`) até o
//! operador apagar. Vídeo no ar não troca no meio: espera sair.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumen_core::media::{MediaFilter, MediaItem, MediaKind};
use lumen_core::GeneralSettings;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::media::media_dir;
use crate::{err, notices, AppState, CmdResult};

/// Conversão pela metade (o Lumen fechou no meio): apagada ao abrir.
const PART: &str = "convertendo-";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Na fila (outro vídeo na frente, ou o automático esperando o telão ficar sem vídeo).
    Waiting,
    Running,
    /// Pronto: entra no lugar quando o vídeo sair do ar.
    Ready,
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    id: i64,
    percent: u8,
    step: Step,
    #[serde(skip)]
    auto: bool,
    #[serde(skip)]
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Conversions {
    jobs: Mutex<VecDeque<Job>>,
    /// A linha que converte está rodando.
    working: AtomicBool,
}

impl Conversions {
    fn list(&self) -> Vec<Job> {
        self.jobs.lock().map(|j| j.iter().cloned().collect()).unwrap_or_default()
    }
}

fn emit(app: &AppHandle) {
    let _ = app.emit("conversions", app.state::<Conversions>().list());
}

fn update(app: &AppHandle, id: i64, f: impl FnOnce(&mut Job)) {
    if let Ok(mut jobs) = app.state::<Conversions>().jobs.lock() {
        if let Some(j) = jobs.iter_mut().find(|j| j.id == id) {
            f(j);
        }
    }
    emit(app);
}

/// Ao abrir: apaga conversões pela metade e vê o formato dos vídeos que ainda não foram vistos.
pub fn start(app: &AppHandle) {
    if let Ok(dir) = media_dir(app) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with(PART) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    look_at_new(app, vec![]);
}

/// Vê o formato dos vídeos novos, fora da linha da interface. `imported`: os que acabaram de
/// entrar (o automático converte só esses, nunca a biblioteca antiga).
pub fn look_at_new(app: &AppHandle, imported: Vec<i64>) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("lumen-formatos".into()).spawn(move || {
        let Ok(dir) = media_dir(&app) else { return };
        let engine = app.state::<AppState>().engine.clone();
        let videos = engine.db().list_media(MediaFilter::Videos, "").unwrap_or_default();
        let mut heavy = vec![];
        let mut changed = false;
        for m in videos.iter().filter(|m| m.codec.is_empty()) {
            let Some(p) = probe(&dir.join(&m.file)) else { continue };
            let codec = if p.codec.is_empty() { "?" } else { &p.codec };
            tracing::debug!(target: "lumen::video", "formato de “{}”: {codec}", m.name);
            changed |= engine.db().set_media_codec(m.id, codec).is_ok();
            if imported.contains(&m.id) && lumen_core::media::heavy_codec(codec) {
                heavy.push(m.id);
            }
        }
        if changed {
            let _ = app.emit("media", ());
        }
        let auto = GeneralSettings::load(&engine.db()).unwrap_or_default().auto_convert;
        for id in heavy.into_iter().filter(|_| auto) {
            enqueue(&app, id, true);
        }
    });
}

fn enqueue(app: &AppHandle, id: i64, auto: bool) {
    let st = app.state::<Conversions>();
    if let Ok(mut jobs) = st.jobs.lock() {
        match jobs.iter_mut().find(|j| j.id == id) {
            // Pedido à mão de um que esperava no automático: não espera mais o telão.
            Some(j) => j.auto &= auto,
            None => jobs.push_back(Job { id, percent: 0, step: Step::Waiting, auto, cancel: Arc::default() }),
        }
    }
    emit(app);
    if !st.working.swap(true, Ordering::SeqCst) {
        let app = app.clone();
        let _ = std::thread::Builder::new().name("lumen-converter".into()).spawn(move || work(&app));
    }
}

/// A fila: um vídeo por vez, até acabar.
fn work(app: &AppHandle) {
    let st = app.state::<Conversions>();
    loop {
        let video_on = app.state::<AppState>().engine.snapshot().live_media.is_some_and(|m| m.kind == MediaKind::Video);
        let next = {
            let Ok(mut jobs) = st.jobs.lock() else { return };
            jobs.retain(|j| !j.cancel.load(Ordering::Relaxed));
            if jobs.is_empty() {
                st.working.store(false, Ordering::SeqCst);
                return;
            }
            jobs.iter().find(|j| !j.auto || !video_on).cloned()
        };
        let Some(job) = next else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        let name = app.state::<AppState>().engine.db().get_media(job.id).map(|m| m.name).unwrap_or_default();
        match convert_one(app, &job) {
            Ok(true) => {
                tracing::info!("vídeo convertido: {name}");
                notices::add(app, notices::Level::Info, "media", &format!("Vídeo convertido: {name}"), "O original ficou guardado (menu ⋮ do vídeo, na Mídia).", !job.auto);
            }
            Ok(false) => tracing::info!("conversão cancelada: {name}"),
            Err(e) => {
                tracing::warn!("não consegui converter “{name}”: {e}");
                notices::add(app, notices::Level::Error, "media", &format!("Não consegui converter “{name}”"), &e, true);
            }
        }
        if let Ok(mut jobs) = st.jobs.lock() {
            jobs.retain(|j| j.id != job.id);
        }
        emit(app);
    }
}

/// Converte e põe no lugar. `false` = cancelado.
fn convert_one(app: &AppHandle, job: &Job) -> CmdResult<bool> {
    let engine = app.state::<AppState>().engine.clone();
    let dir = media_dir(app)?;
    let m = engine.db().get_media(job.id).map_err(err)?;
    let src = dir.join(&m.file);
    let id = uuid::Uuid::new_v4().simple().to_string();
    let part = Part(dir.join(format!("{PART}{id}.mp4")));
    update(app, job.id, |j| j.step = Step::Running);
    let mut shown = 0;
    let done = convert(&src, &part.0, &job.cancel, &mut |p| {
        if p != shown {
            shown = p;
            update(app, job.id, |j| j.percent = p);
        }
    })?;
    if !done {
        return Ok(false);
    }
    // No ar: não troca no meio.
    update(app, job.id, |j| (j.step, j.percent) = (Step::Ready, 100));
    while engine.snapshot().live_media.is_some_and(|l| l.id == m.id) {
        if job.cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // Pode ter sido apagado da biblioteca nesse meio tempo.
    let now = engine.db().get_media(job.id).map_err(|_| "O vídeo foi apagado da biblioteca.".to_string())?;
    let file = format!("{id}.mp4");
    std::fs::rename(&part.0, dir.join(&file)).map_err(err)?;
    let size = std::fs::metadata(dir.join(&file)).map(|f| f.len()).unwrap_or(0);
    // Convertido de novo: o original continua sendo o primeiro arquivo.
    let original = now.original.clone().unwrap_or_else(|| now.file.clone());
    if let Err(e) = engine.db().swap_media_file(m.id, &file, "h264", size, Some(&original)) {
        let _ = std::fs::remove_file(dir.join(&file));
        return Err(err(e));
    }
    if now.file != original {
        let _ = std::fs::remove_file(dir.join(&now.file));
    }
    engine.media_file_changed(m.id, &now.file, &file);
    let _ = app.emit("media", ());
    Ok(true)
}

/// Arquivo pela metade: some se a conversão não chegar ao fim.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

// ---------- ffmpeg ----------

#[derive(Debug, Default, PartialEq)]
struct Probe {
    /// Vazio = sem imagem que o ffmpeg reconheça.
    codec: String,
    duration_ms: u64,
}

/// O que o ffmpeg diz do arquivo. `None` = o ffmpeg não abriu.
fn probe(file: &Path) -> Option<Probe> {
    let mut cmd = ffmpeg();
    cmd.arg("-i").arg(file).stdout(Stdio::null()).stderr(Stdio::piped());
    let out = cmd.output().ok()?;
    Some(parse_probe(&String::from_utf8_lossy(&out.stderr)))
}

/// Lê "Duration: 00:03:56.26" e "Stream #0:0…: Video: av1 (Main)…" (a capa de um arquivo,
/// "attached pic", não conta).
fn parse_probe(text: &str) -> Probe {
    let mut p = Probe::default();
    for line in text.lines().map(str::trim) {
        if let Some(d) = line.strip_prefix("Duration: ") {
            p.duration_ms = d.split(',').next().and_then(parse_clock).unwrap_or(0);
        } else if line.starts_with("Stream #") && p.codec.is_empty() && !line.contains("attached pic") {
            if let Some((_, v)) = line.split_once("Video: ") {
                p.codec = v.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("").to_lowercase();
            }
        }
    }
    p
}

/// "00:03:56.26" → milissegundos.
fn parse_clock(s: &str) -> Option<u64> {
    let mut it = s.trim().split(':');
    let (h, m, s) = (it.next()?.parse::<f64>().ok()?, it.next()?.parse::<f64>().ok()?, it.next()?.parse::<f64>().ok()?);
    Some(((h * 3600.0 + m * 60.0 + s) * 1000.0) as u64)
}

fn ffmpeg() -> Command {
    let mut cmd = Command::new(lumen_core::tools::program("ffmpeg"));
    cmd.args(["-hide_banner", "-nostdin", "-y"]).stdin(Stdio::null());
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: só chamadas simples do sistema entre o fork e o exec.
        unsafe {
            cmd.pre_exec(|| {
                // Prioridade baixa: o telão e as câmeras vêm antes.
                libc::setpriority(libc::PRIO_PROCESS, 0, 15);
                // Se o Lumen cair, a conversão para junto.
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0000_4000); // sem janela de console, prioridade baixa
    }
    cmd
}

/// Quem comprime, do mais rápido ao que funciona em todo computador.
const ENCODERS: &[&[&str]] = &[
    // NVIDIA.
    &["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-cq", "22", "-b:v", "0"],
    // Processador.
    &["-c:v", "libx264", "-preset", "veryfast", "-crf", "20"],
];

/// Converte `src` para MP4 (H.264 + AAC) em `out`. `false` = cancelado.
fn convert(src: &Path, out: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(u8)) -> CmdResult<bool> {
    let before = probe(src).ok_or("Falta o ffmpeg (vem junto do programa instalado).")?;
    let mut last = String::new();
    for enc in ENCODERS {
        tracing::debug!(target: "lumen::video", "convertendo {} com {}", src.display(), enc[1]);
        match run(src, out, enc, before.duration_ms, cancel, progress) {
            Ok(false) => return Ok(false),
            Ok(true) => {
                // Confere antes de trocar: abre, é H.264 e tem a mesma duração.
                let after = probe(out).unwrap_or_default();
                let slack = 1500 + before.duration_ms / 50;
                if after.codec == "h264" && (before.duration_ms == 0 || after.duration_ms.abs_diff(before.duration_ms) <= slack) {
                    return Ok(true);
                }
                last = "O arquivo convertido saiu incompleto.".into();
            }
            Err(e) => last = e,
        }
        // Sem espaço: tentar de outro jeito não adianta.
        if last.contains("espaço") {
            break;
        }
    }
    Err(last)
}

fn run(src: &Path, out: &Path, enc: &[&str], duration_ms: u64, cancel: &AtomicBool, progress: &mut dyn FnMut(u8)) -> CmdResult<bool> {
    let mut cmd = ffmpeg();
    cmd.args(["-loglevel", "error", "-nostats", "-progress", "pipe:1", "-i"]).arg(src);
    cmd.args(["-map", "0:v:0", "-map", "0:a:0?"]).args(enc);
    // Lados pares (o formato exige) e a cor que toda placa de vídeo abre.
    cmd.args(["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-pix_fmt", "yuv420p"]);
    cmd.args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]).arg(out);
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("O ffmpeg não abriu: {e}"))?;
    let mut errors = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = errors.read_to_string(&mut s);
        s
    });
    // O ffmpeg escreve o andamento duas vezes por segundo.
    for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        // `out_time_us` (e o `out_time_ms`, que apesar do nome também) vem em microssegundos.
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<u64>().ok()) {
            if let Some(p) = (us / 10).checked_div(duration_ms) {
                progress(p.min(99) as u8);
            }
        }
    }
    let status = child.wait().map_err(err)?;
    let errors = reader.join().unwrap_or_default();
    if cancel.load(Ordering::Relaxed) {
        return Ok(false);
    }
    if status.success() {
        return Ok(true);
    }
    tracing::debug!(target: "lumen::video", "ffmpeg ({}) não converteu: {}", enc[1], errors.trim());
    Err(if errors.contains("No space left") {
        "Não há espaço no disco.".into()
    } else {
        errors.trim().lines().last().unwrap_or("O ffmpeg parou sem dizer por quê.").to_string()
    })
}

// ---------- Comandos ----------

/// Vídeos na fila ou sendo convertidos.
pub fn converting(app: &AppHandle) -> Vec<i64> {
    app.state::<Conversions>().list().iter().map(|j| j.id).collect()
}

#[tauri::command]
pub fn conversions(app: AppHandle) -> Vec<Job> {
    app.state::<Conversions>().list()
}

#[tauri::command]
pub fn convert_media(app: AppHandle, id: i64) -> CmdResult<()> {
    let m = app.state::<AppState>().engine.db().get_media(id).map_err(err)?;
    if m.kind != MediaKind::Video {
        return Err("Só vídeos podem ser convertidos.".into());
    }
    enqueue(&app, id, false);
    Ok(())
}

#[tauri::command]
pub fn cancel_conversion(app: AppHandle, id: i64) {
    // Marca e tira os que ainda não começaram; o que está rodando sai quando o ffmpeg parar.
    if let Ok(mut jobs) = app.state::<Conversions>().jobs.lock() {
        jobs.iter().filter(|j| j.id == id).for_each(|j| j.cancel.store(true, Ordering::Relaxed));
        jobs.retain(|j| j.id != id || j.step != Step::Waiting);
    }
    emit(&app);
}

/// O vídeo está no ar ou sendo convertido: não mexe nos arquivos dele.
fn free(app: &AppHandle, m: &MediaItem) -> CmdResult<()> {
    if converting(app).contains(&m.id) {
        return Err("Este vídeo está sendo convertido.".into());
    }
    if app.state::<AppState>().engine.snapshot().live_media.is_some_and(|l| l.id == m.id) {
        return Err("Este vídeo está no telão. Tire do ar primeiro.".into());
    }
    Ok(())
}

/// Volta ao arquivo de antes da conversão e apaga o convertido.
#[tauri::command]
pub fn restore_original(app: AppHandle, id: i64) -> CmdResult<()> {
    let dir = media_dir(&app)?;
    let engine = app.state::<AppState>().engine.clone();
    let m = engine.db().get_media(id).map_err(err)?;
    free(&app, &m)?;
    let original = m.original.clone().ok_or("Este vídeo não tem o original guardado.")?;
    let path = dir.join(&original);
    let size = std::fs::metadata(&path).map_err(|_| "O arquivo original não está mais na pasta da mídia.")?.len();
    let codec = probe(&path).map(|p| p.codec).unwrap_or_default();
    engine.db().swap_media_file(id, &original, &codec, size, None).map_err(err)?;
    engine.media_file_changed(id, &m.file, &original);
    let _ = std::fs::remove_file(dir.join(&m.file));
    let _ = app.emit("media", ());
    Ok(())
}

/// Apaga o original guardado (libera espaço). Não tem volta.
#[tauri::command]
pub fn delete_original(app: AppHandle, id: i64) -> CmdResult<()> {
    let dir = media_dir(&app)?;
    let engine = app.state::<AppState>().engine.clone();
    let original = engine.db().get_media(id).map_err(err)?.original.ok_or("Este vídeo não tem o original guardado.")?;
    engine.db().forget_media_original(id).map_err(err)?;
    let _ = std::fs::remove_file(dir.join(original));
    let _ = app.emit("media", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_ffmpeg_says() {
        let text = "Input #0, mov,mp4, from 'a.mp4':\n  Duration: 00:03:56.26, start: 0.000000, bitrate: 429 kb/s\n  Stream #0:0[0x1](und): Video: av1 (libdav1d) (Main) (av01 / 0x31307661), yuv420p(tv, bt709), 1280x720, 23.98 fps\n  Stream #0:1[0x2](und): Audio: aac (LC)\n";
        assert_eq!(parse_probe(text), Probe { codec: "av1".into(), duration_ms: 236_260 });
        let cover = "  Duration: N/A, bitrate: N/A\n  Stream #0:0: Video: mjpeg, yuvj420p, 600x600 (attached pic)\n  Stream #0:1: Video: mpeg2video (Main), yuv420p\n";
        assert_eq!(parse_probe(cover), Probe { codec: "mpeg2video".into(), duration_ms: 0 });
        assert_eq!(parse_probe("nada: Invalid data found when processing input"), Probe::default());
    }

    fn make(dir: &Path, seconds: &str) -> Option<PathBuf> {
        let src = dir.join("antes.mkv");
        // Lado ímpar e formato antigo, com som.
        let ok = ffmpeg()
            .args(["-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=s=321x241:r=25", "-f", "lavfi", "-i", "sine", "-t", seconds])
            .args(["-c:v", "mpeg4", "-c:a", "libmp3lame"])
            .arg(&src)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            eprintln!("sem ffmpeg, pulando");
        }
        ok.then_some(src)
    }

    #[test]
    fn converts_to_h264_showing_the_progress() {
        let dir = tempfile::tempdir().unwrap();
        let Some(src) = make(dir.path(), "4") else { return };
        let out = dir.path().join("depois.mp4");
        let mut seen = vec![];
        assert_eq!(convert(&src, &out, &AtomicBool::new(false), &mut |p| seen.push(p)), Ok(true));
        let p = probe(&out).unwrap();
        assert_eq!(p.codec, "h264");
        assert!(p.duration_ms.abs_diff(4000) < 300, "{} ms", p.duration_ms);
        assert!(!seen.is_empty() && seen.iter().all(|p| *p <= 99), "{seen:?}");
        // Todo computador tem o caminho pelo processador.
        let cpu = dir.path().join("cpu.mp4");
        assert_eq!(run(&src, &cpu, ENCODERS[1], 4000, &AtomicBool::new(false), &mut |_| {}), Ok(true));
        assert_eq!(probe(&cpu).unwrap().codec, "h264");
    }

    #[test]
    fn cancel_and_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let Some(src) = make(dir.path(), "4") else { return };
        let out = dir.path().join("depois.mp4");
        assert_eq!(convert(&src, &out, &AtomicBool::new(true), &mut |_| {}), Ok(false));
        let bad = dir.path().join("ruim.mp4");
        std::fs::write(&bad, b"isto nao e um video").unwrap();
        assert!(convert(&bad, &out, &AtomicBool::new(false), &mut |_| {}).is_err());
        let part = Part(dir.path().join("convertendo-x.mp4"));
        std::fs::write(&part.0, b"x").unwrap();
        let path = part.0.clone();
        drop(part);
        assert!(!path.exists());
    }
}
