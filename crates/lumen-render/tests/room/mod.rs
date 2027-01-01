//! Um sistema de som só dos testes: um PipeWire à parte, com duas saídas de mentira ("mesa" e
//! "fora"). Não toca nada e não encosta no som do computador.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
pub struct Room {
    pub dir: PathBuf,
    kids: Vec<Child>,
}

impl Room {
    pub fn open() -> Option<Self> {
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

    pub fn start(&mut self, c: &mut Command) {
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

pub fn until(ms: u64, mut ok: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_millis(ms) {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    ok()
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

/// 30 s de um tom a -6 dB, em estéreo.
pub fn tone(dir: &std::path::Path) -> String {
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
pub fn heard_at(sink: &str) -> u16 {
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

pub fn near(got: u16, want: f64) -> bool {
    (got as f64 - want).abs() < want * 0.12 + 40.0
}
