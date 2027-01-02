//! Vídeo projetado direto do celular: um servidor de mentira faz o papel do app, a rede cai no meio
//! e o vídeo tem que esperar e seguir de onde parou. Sem libmpv ou ffmpeg, avisa e passa.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_core::{engine::now_ms, Command, Db, Engine};
use lumen_render::gpu::Gpu;
use lumen_render::output::{Output, Settings};

/// Entrega `file` a `rate` bytes por segundo, com `Range`; com `down`, corta tudo.
fn phone(file: PathBuf, rate: usize, down: Arc<AtomicBool>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (file, down) = (file.clone(), down.clone());
            std::thread::spawn(move || {
                let _ = serve(s, &file, rate, &down);
            });
        }
    });
    port
}

fn serve(mut s: TcpStream, file: &Path, rate: usize, down: &AtomicBool) -> std::io::Result<()> {
    if down.load(Relaxed) {
        return Ok(());
    }
    let mut from = 0u64;
    let mut ranged = false;
    for line in BufReader::new(s.try_clone()?).lines() {
        let line = line?.to_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(r) = line.strip_prefix("range: bytes=") {
            from = r.split('-').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            ranged = true;
        }
    }
    let mut f = std::fs::File::open(file)?;
    let size = f.metadata()?.len();
    f.seek(SeekFrom::Start(from))?;
    let status = if ranged { "206 Partial Content" } else { "200 OK" };
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{size}\r\nConnection: close\r\n\r\n",
        size - from,
        size - 1
    )?;
    let mut buf = vec![0; rate / 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 || down.load(Relaxed) {
            return Ok(());
        }
        s.write_all(&buf[..n])?;
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn video_survives_the_phone_leaving_the_wifi() {
    let Ok(gpu) = Gpu::new(lumen_render::instance(), None).map(Arc::new) else { return eprintln!("sem placa de vídeo, pulando") };
    if lumen_render::mpv::api().is_none() {
        return eprintln!("sem libmpv, pulando");
    }
    let dir = std::env::temp_dir().join(format!("lumen-celular-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("v.mp4");
    // Como o celular grava: o índice no fim do arquivo.
    let made = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30", "-t", "14"])
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-b:v", "3M", "-minrate", "3M", "-maxrate", "3M", "-bufsize", "1M", "-x264-params", "nal-hrd=cbr", "-pix_fmt", "yuv420p"])
        .arg(&file)
        .status()
        .is_ok_and(|s| s.success());
    if !made {
        return eprintln!("sem ffmpeg, pulando");
    }
    let rate = std::fs::metadata(&file).unwrap().len() as usize / 14;
    let down = Arc::new(AtomicBool::new(false));
    let port = phone(file, rate * 3 / 2, down.clone());

    let e = Engine::new(Db::open_in_memory().unwrap());
    let source = lumen_core::remote::register("127.0.0.1".parse().unwrap(), &format!(":{port}/v/abc")).unwrap();
    e.apply(Command::ShowRemote { kind: lumen_core::MediaKind::Video, source, name: "Testemunho".into(), duration_ms: 14_000 }).unwrap();
    // `audible`: é o telão principal que conta que está esperando (o vídeo do teste não tem som).
    let mut o = Output::new(gpu, Settings { media_dir: dir.clone(), audible: true, ..Settings::default() }, Box::new(|_| None));
    o.resize(320, 180);

    // Roda o telão e o relógio do Lumen; devolve onde o vídeo está.
    let mut run = |until: &mut dyn FnMut(u64, bool) -> bool, limit: u64| -> (u64, bool) {
        let t = Instant::now();
        loop {
            let now = now_ms();
            e.tick(now);
            o.set_state(e.snapshot());
            o.render_rgba();
            let pos = e.snapshot().playback.position_at(now);
            if until(pos, lumen_core::remote::wait(now).is_some()) {
                return (pos, true);
            }
            if t.elapsed() > Duration::from_secs(limit) {
                return (pos, false);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    };

    let (pos, ok) = run(&mut |p, wait| p > 2_500 && !wait, 15);
    assert!(ok, "não começou: {pos} ms");
    down.store(true, Relaxed);
    let (stopped, ok) = run(&mut |_, wait| wait, 12);
    assert!(ok, "não percebeu a queda ({stopped} ms)");
    // Três segundos fora: o relógio do Lumen espera junto.
    let t = Instant::now();
    let (held, _) = run(&mut |_, _| t.elapsed() > Duration::from_secs(3), 5);
    assert!(held < stopped + 700, "o relógio andou sem o vídeo: {stopped} → {held}");
    down.store(false, Relaxed);
    let (back, ok) = run(&mut |p, wait| !wait && p > held + 1_500, 15);
    assert!(ok && back < held + 2_500, "não seguiu de onde parou: {held} → {back}");
    eprintln!("parou em {stopped} ms, segurou em {held} ms, voltou e está em {back} ms");
    // E vai até o fim, quando sai do ar sozinho.
    let (end, ok) = run(&mut |p, _| p == 0 || e.snapshot().live_media.is_none(), 20);
    assert!(ok, "não acabou ({end} ms)");
    let _ = std::fs::remove_dir_all(dir);
}
