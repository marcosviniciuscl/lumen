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
use lumen_render::sound::{own_volume, Follow};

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
  { factory = adapter args = { factory.name = support.null-audio-sink node.name = mesa media.class = Audio/Sink audio.position = "FL,FR" object.linger = true } }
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
}
