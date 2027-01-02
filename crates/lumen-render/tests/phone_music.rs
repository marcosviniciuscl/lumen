//! Música projetada direto do celular: a rede cai no meio e ela tem que esperar e seguir de onde
//! parou. Toca num PipeWire só do teste (`room`); sem ele, sem libmpv ou sem ffmpeg, avisa e passa.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_core::{engine::now_ms, Command, Db, Engine, MediaKind};
use lumen_render::sound::{meter, Lead, Track};

#[allow(dead_code)]
mod room;

static LEAD: Lead = Lead::new();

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
        "HTTP/1.1 {status}\r\nContent-Type: audio/mpeg\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{size}\r\nConnection: close\r\n\r\n",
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
fn music_survives_the_phone_leaving_the_wifi() {
    let Some(api) = lumen_render::mpv::api() else { return eprintln!("sem libmpv, pulando") };
    let Some(_room) = room::Room::open() else { return eprintln!("sem PipeWire ou WirePlumber 0.5, pulando") };
    let dir = std::env::temp_dir().join(format!("lumen-celular-musica-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("m.mp3");
    let made = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "sine=f=440", "-t", "14", "-b:a", "320k"])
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
    let source = lumen_core::remote::register("127.0.0.1".parse().unwrap(), &format!(":{port}/v/som")).unwrap();
    let url = lumen_core::remote::url(&source).unwrap();
    e.apply(Command::ShowRemote { kind: MediaKind::Audio, source, name: "Louvor".into(), duration_ms: 14_000 }).unwrap();
    // Só pelo PipeWire do teste.
    let mut t = Track::new(api, Some("pipewire")).unwrap();
    t.lead(meter::MUSIC, &LEAD);

    let mut run = |until: &mut dyn FnMut(u64, bool) -> bool, limit: u64| -> (u64, bool) {
        let started = Instant::now();
        loop {
            let now = now_ms();
            e.tick(now);
            let s = e.snapshot();
            t.follow(&url, false, &s.audio_playback, 14_000, now);
            let pos = e.snapshot().audio_playback.position_at(now);
            if until(pos, lumen_core::remote::wait(now).is_some()) {
                return (pos, true);
            }
            if started.elapsed() > Duration::from_secs(limit) {
                return (pos, false);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    };

    let (pos, ok) = run(&mut |p, wait| p > 2_500 && !wait, 15);
    assert!(ok, "não começou: {pos} ms");
    down.store(true, Relaxed);
    let (stopped, ok) = run(&mut |_, wait| wait, 14);
    assert!(ok, "não percebeu a queda ({stopped} ms)");
    let out = Instant::now();
    let (held, _) = run(&mut |_, _| out.elapsed() > Duration::from_secs(3), 5);
    assert!(held < stopped + 700, "o relógio andou sem a música: {stopped} → {held}");
    down.store(false, Relaxed);
    let (back, ok) = run(&mut |p, wait| !wait && p > held + 1_500, 16);
    assert!(ok && back < held + 2_500, "não seguiu de onde parou: {held} → {back}");
    eprintln!("parou em {stopped} ms, segurou em {held} ms, voltou e está em {back} ms");
    let _ = std::fs::remove_dir_all(dir);
}
