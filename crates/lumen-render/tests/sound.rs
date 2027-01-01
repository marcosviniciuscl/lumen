//! O sistema de som não pode deixar o Lumen no mudo. O PipeWire guarda o mudo por tipo de som
//! (vídeo, música) e o aplica em quem abrir depois; já calou o vídeo no meio de uma reunião.
//!
//! O teste abre um PipeWire só dele, com uma saída de mentira: não toca nada e não encosta no som
//! do computador. Sem o PipeWire, o WirePlumber 0.5 ou a libmpv, não há o que testar.
#![cfg(target_os = "linux")]

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumen_core::model::Playback;
use lumen_render::mpv::{self, Api, Player, PlayerOptions};
use lumen_render::route::BrowserRoute;
use lumen_render::sound::{meter, own_volume, Follow, Lead, Track, BROWSER_SINK};

const CONF: &str = r#"
context.properties = { core.daemon = true core.name = pipewire-0 support.dbus = false module.x11.bell = false }
context.spa-libs = { audio.convert.* = audioconvert/libspa-audioconvert support.* = support/libspa-support }
context.modules = [
  { name = libpipewire-module-protocol-native }
  { name = libpipewire-module-metadata }
  { name = libpipewire-module-spa-node-factory }
  { name = libpipewire-module-client-node }
  { name = libpipewire-module-access }
  { name = libpipewire-module-adapter }
  { name = libpipewire-module-link-factory }
  { name = libpipewire-module-session-manager }
]
context.objects = [
  { factory = spa-node-factory args = { factory.name = support.node.driver node.name = Dummy-Driver priority.driver = 8000 } }
  { factory = adapter args = { factory.name = support.null-audio-sink node.name = mesa media.class = Audio/Sink audio.position = "FL,FR" object.linger = true priority.session = 1000 } }
  { factory = adapter args = { factory.name = support.null-audio-sink node.name = fora media.class = Audio/Sink audio.position = "FL,FR" object.linger = true priority.session = 900 } }
]
"#;

/// O sistema de som separado; fecha ao sair.
struct Room {
    dir: PathBuf,
    kids: Vec<Child>,
}

impl Room {
    fn open() -> Option<Self> {
        let found = |p: &str| Command::new(p).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        // O perfil "policy" (sem mexer nas placas de som) existe a partir do WirePlumber 0.5.
        let policy = std::fs::read_to_string("/usr/share/wireplumber/wireplumber.conf").is_ok_and(|c| c.contains("policy = {"));
        if !policy || !["pipewire", "wireplumber", "pw-dump"].iter().all(|p| found(p)) {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("lumen-som-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("run")).unwrap();
        std::fs::write(dir.join("teste.conf"), CONF).unwrap();
        for (k, v) in [("XDG_RUNTIME_DIR", "run"), ("PIPEWIRE_RUNTIME_DIR", "run"), ("XDG_STATE_HOME", "state")] {
            std::env::set_var(k, dir.join(v));
        }
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nenhum");
        for k in ["PIPEWIRE_REMOTE", "PIPEWIRE_PROPS", "PULSE_SERVER", "PULSE_PROP"] {
            std::env::remove_var(k);
        }
        let mut room = Room { dir, kids: vec![] };
        let conf = room.dir.join("teste.conf");
        room.start(Command::new("pipewire").arg("-c").arg(conf));
        assert!(until(5000, || room.dir.join("run/pipewire-0").exists()), "o PipeWire do teste não abriu");
        room.start(Command::new("wireplumber").args(["-p", "policy"]));
        std::thread::sleep(Duration::from_millis(1000));
        Some(room)
    }

    fn start(&mut self, c: &mut Command) {
        self.kids.push(c.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        for k in self.kids.iter_mut().rev() {
            let _ = k.kill();
            let _ = k.wait();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn until(ms: u64, mut ok: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_millis(ms) {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    ok()
}

/// O som do Lumen como o sistema o vê: número, mudo e volume.
fn stream() -> Option<(u64, bool, f64)> {
    let out = Command::new("pw-dump").output().unwrap().stdout;
    let all: Vec<serde_json::Value> = serde_json::from_slice(&out).unwrap_or_default();
    all.iter().find(|o| o["info"]["props"]["media.class"] == "Stream/Output/Audio").and_then(|o| {
        let p = o["info"]["params"]["Props"].as_array()?.iter().find(|p| p["mute"].is_boolean())?;
        Some((o["id"].as_u64()?, p["mute"].as_bool()?, p["channelVolumes"][0].as_f64()?))
    })
}

/// Alguém de fora põe o som do Lumen no mudo.
fn mute_from_outside() {
    let (id, ..) = stream().expect("o Lumen devia estar tocando");
    let ok = Command::new("wpctl").args(["set-mute", &id.to_string(), "1"]).status().unwrap().success();
    assert!(ok && until(1000, || stream().is_some_and(|s| s.1)), "o mudo de fora não pegou");
}

fn player(api: &Arc<Api>, video: bool) -> Player {
    // Só pelo PipeWire: sem ele, nada de procurar outra saída (seria a do computador).
    let opts = PlayerOptions { audio: true, hwdec: false, video, device: Some("pipewire".into()) };
    let mut p = Player::new(api.clone(), &opts).unwrap();
    let src = if video { "av://lavfi:testsrc=s=320x180:r=25[out0];sine=f=440[out1]" } else { "av://lavfi:sine=f=440" };
    p.load(src, false).unwrap();
    p
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

#[test]
fn system_never_keeps_lumen_muted() {
    let Some(api) = mpv::api() else { return };
    let Some(_room) = Room::open() else {
        eprintln!("sem PipeWire ou WirePlumber 0.5: nada a testar");
        return;
    };

    // 1. No mudo no meio do vídeo ou da música: o Lumen tira, quantas vezes for preciso.
    for video in [true, false] {
        let what = if video { "vídeo" } else { "música" };
        let mut p = player(&api, video);
        let mut follow = Follow::default();
        let pb = Playback { playing: true, position_ms: 0, at_ms: now_ms(), ..Default::default() };
        let mut play = |p: &mut Player, ms: u64| {
            until(ms, || {
                if video {
                    p.render((320, 180));
                } else {
                    p.drain_events();
                }
                follow.apply(p, &pb, false, 0, true, now_ms());
                false
            });
        };
        play(&mut p, 1000);
        for turn in 1..=3 {
            mute_from_outside();
            play(&mut p, 1000);
            assert_eq!(stream().map(|s| s.1), Some(false), "{what}: continuou no mudo na {turn}ª vez");
        }
    }

    // 2. O sistema guarda o mudo e o volume baixo de um e os aplica no próximo.
    let start = |video: bool| {
        let p = player(&api, video);
        assert!(until(3000, || stream().is_some()), "o player não abriu o som");
        std::thread::sleep(Duration::from_millis(300));
        p
    };
    for video in [true, false] {
        let p = start(video);
        mute_from_outside();
        let id = stream().unwrap().0.to_string();
        Command::new("wpctl").args(["set-volume", &id, "0.5"]).status().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        drop(p);
        assert!(until(2000, || stream().is_none()));
    }
    let p = start(true);
    assert_eq!(stream().map(|s| s.1), Some(true), "o sistema não guardou o mudo: o teste não prova nada");
    drop(p);
    assert!(until(2000, || stream().is_none()));

    // Com o som próprio, o Lumen já abre com som e no volume dele.
    own_volume();
    for video in [true, false] {
        let p = start(video);
        let (_, muted, volume) = stream().unwrap();
        assert!(!muted && volume > 0.99, "abriu com o mudo ou o volume guardado: {muted} {volume}");
        drop(p);
        assert!(until(2000, || stream().is_none()));
    }

    // 3. O Visualizar (`preview.rs`) nasce sem abrir saída nenhuma; o som entra e sai tocando.
    let opts = PlayerOptions { audio: false, hwdec: false, video: true, device: Some("pipewire".into()) };
    let mut p = Player::new(api.clone(), &opts).unwrap();
    p.load("av://lavfi:testsrc=s=320x180:r=25[out0];sine=f=440[out1]", false).unwrap();
    let mut drawn = false;
    let heard = until(1500, || {
        drawn |= p.render((320, 180));
        stream().is_some()
    });
    assert!(drawn && !heard, "a prévia sem saída do técnico não pode tocar");
    for on in [true, false] {
        p.set("aid", if on { "auto" } else { "no" });
        let ok = until(3000, || {
            p.render((320, 180));
            stream().is_some() == on
        });
        assert!(ok, "som do técnico: {on}");
    }
    drop(p);
    assert!(until(2000, || stream().is_none()));

    two_outputs_play_together(&api, &_room);
    browser_reaches_every_output(&_room);
}

/// 30 s de um tom a -6 dB, em estéreo.
fn tone(dir: &std::path::Path) -> String {
    let n = 48_000u32 * 30;
    let mut b = Vec::with_capacity(n as usize * 4 + 44);
    b.extend(b"RIFF");
    b.extend((36 + n * 4).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1, 0, 2, 0]);
    b.extend(48_000u32.to_le_bytes());
    b.extend(192_000u32.to_le_bytes());
    b.extend([4, 0, 16, 0]);
    b.extend(b"data");
    b.extend((n * 4).to_le_bytes());
    for i in 0..n {
        let s = (((i as f64 * 0.06).sin() * 16_384.0) as i16).to_le_bytes();
        b.extend(s);
        b.extend(s);
    }
    let p = dir.join("tom.wav");
    std::fs::write(&p, b).unwrap();
    p.to_string_lossy().into_owned()
}

/// Pico (0 a 32768) do que sai num aparelho, ouvido por 0,7 s.
fn heard_at(sink: &str) -> u16 {
    use std::io::Read;
    let mut c = Command::new("pw-record")
        .args(["-P", "{ stream.capture.sink=true }", "--target", sink, "--rate", "8000", "--channels", "1", "--format", "s16", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut b = vec![0u8; 11_200];
    c.stdout.take().unwrap().read_exact(&mut b).unwrap();
    let _ = c.kill();
    let _ = c.wait();
    b[1600..].as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s).unsigned_abs()).max().unwrap()
}

fn near(got: u16, want: f64) -> bool {
    (got as f64 - want).abs() < want * 0.12 + 40.0
}

/// A mesma música em duas saídas: juntas (sem eco), cada uma no volume dela, e medida.
fn two_outputs_play_together(api: &Arc<Api>, room: &Room) {
    static LEAD: Lead = Lead::new();
    let file = tone(&room.dir);
    let mut a = Track::new(api.clone(), Some("pipewire/mesa")).unwrap();
    a.lead(meter::MUSIC, &LEAD);
    let pb = Playback { playing: true, position_ms: 0, at_ms: now_ms(), volume: 100, ..Default::default() };
    until(600, || {
        a.follow(&file, false, &pb, 30_000, now_ms());
        false
    });
    // A segunda entra com a música já tocando.
    let mut b = Track::new(api.clone(), Some("pipewire/fora")).unwrap();
    b.set_gain(0.5);
    let mut apart = f64::MAX;
    let mut level = 0.0f32;
    let mut go = |ms| {
        until(ms, || {
            a.follow(&file, false, &pb, 30_000, now_ms());
            b.follow(&file, false, &pb, 30_000, now_ms());
            b.chase(&LEAD, true, None);
            level = level.max(meter::levels()[meter::MUSIC]);
            if let (Some(x), Some(y)) = (a.heard(), b.heard()) {
                apart = x - y;
            }
            false
        });
    };
    go(7000);
    let (inside, outside) = std::thread::scope(|s| {
        let h = s.spawn(|| (heard_at("mesa"), heard_at("fora")));
        go(3500);
        h.join().unwrap()
    });
    eprintln!("duas saídas: {:.1} ms de diferença; picos {inside} e {outside}; medidor {level:.2}", apart * 1000.0);
    assert!(apart.abs() < 0.03, "as saídas não tocam juntas: {apart}");
    assert!(near(inside, 16_384.0) && near(outside, 2_048.0), "volume de cada saída: {inside} {outside}");
    assert!((0.85..0.95).contains(&level), "o medidor devia marcar -6 dB: {level}");
}

/// O som do navegador: uma saída de mentira que chega às escolhidas, cada uma no volume dela.
fn browser_reaches_every_output(room: &Room) {
    let mut r = BrowserRoute::open().expect("a saída do navegador não abriu");
    let mut page = Command::new("pw-play").args(["--target", BROWSER_SINK]).arg(room.dir.join("tom.wav")).spawn().unwrap();
    let wait = |r: &mut BrowserRoute, legs: &[(Option<String>, u8)], ms| {
        until(ms, || {
            r.apply(legs);
            meter::levels();
            r.listen();
            false
        });
    };
    let (mesa, fora) = (Some("mesa".to_string()), Some("fora".to_string()));
    wait(&mut r, &[(mesa.clone(), 100), (fora.clone(), 50)], 2600);
    assert!(!r.settling());
    let (inside, outside) = (heard_at("mesa"), heard_at("fora"));
    wait(&mut r, &[(mesa.clone(), 100), (fora.clone(), 100)], 300);
    let level = meter::levels()[meter::BROWSER];
    eprintln!("navegador: picos {inside} e {outside}; medidor {level:.2}");
    assert!(near(inside, 16_384.0) && near(outside, 2_048.0), "volume de cada saída: {inside} {outside}");
    assert!((0.85..0.95).contains(&level), "medidor do navegador: {level}");
    // Mudou o volume e tirou uma saída, com a página tocando.
    assert!(near(heard_at("fora"), 16_384.0));
    wait(&mut r, &[(fora, 100)], 300);
    assert_eq!(heard_at("mesa"), 0, "a saída tirada continuou tocando");
    let _ = page.kill();
    let _ = page.wait();
    drop(r);
    let left = || String::from_utf8_lossy(&Command::new("pw-dump").output().unwrap().stdout).contains("lumen_nav");
    assert!(until(2000, || !left()), "sobrou uma saída do Lumen no sistema");
}
