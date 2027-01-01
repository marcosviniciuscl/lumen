//! O som do navegador embutido em várias saídas (Linux com PipeWire).
//!
//! O Electron só toca numa saída. Aqui ele toca numa saída de mentira (`BROWSER_SINK`), e um
//! `pw-loopback` por saída escolhida leva o som até ela, com o volume dela. Os programas são do
//! próprio PipeWire; sem eles, o navegador toca direto na saída da igreja, como antes.
//!
//! Nada sobra no sistema: a saída de mentira existe só enquanto o `pw-cli` que a criou está aberto,
//! e todos os filhos morrem junto com a thread que os abriu. Por isso use sempre a mesma thread,
//! uma que dure o programa todo (a "som").

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::sound::{meter, BROWSER_SINK};

/// Uma saída: o nome dela no PipeWire (`None` = a padrão do sistema) e o volume, em %.
pub type Leg = (Option<String>, u8);

struct Wire {
    sink: Option<String>,
    volume: u8,
    node: String,
    child: Child,
    born: Instant,
    /// Quantas vezes o volume já foi mandado (a saída demora um pouco a existir).
    told: u8,
}

pub struct BrowserRoute {
    /// Segura a saída de mentira.
    owner: Child,
    wires: Vec<Wire>,
    ear: Option<Child>,
    count: u32,
}

pub(crate) fn command(program: &str) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: prctl só marca o processo novo para morrer junto com quem o abriu.
        unsafe {
            c.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            })
        };
    }
    c
}

pub(crate) fn close(c: &mut Child) {
    let _ = c.kill();
    let _ = c.wait();
}

/// Cria uma saída de mentira, que existe enquanto o processo devolvido viver. `None`: sem PipeWire
/// (ou sem os programas dele).
pub(crate) fn fake_sink(name: &str, label: &str) -> Option<Child> {
    if !cfg!(target_os = "linux") || !command("pw-loopback").arg("--version").status().is_ok_and(|s| s.success()) {
        return None;
    }
    let mut owner = command("pw-cli").stdin(Stdio::piped()).spawn().ok()?;
    // `priority.session` baixa: nunca vira a saída padrão sozinha.
    let node = format!(
        "create-node adapter {{ factory.name=support.null-audio-sink node.name={name} \
         node.description=\"{label}\" media.class=Audio/Sink audio.position=[FL FR] priority.session=1 }}\n"
    );
    let wrote = owner.stdin.as_mut().is_some_and(|i| i.write_all(node.as_bytes()).and_then(|()| i.flush()).is_ok());
    let t0 = Instant::now();
    while wrote && t0.elapsed() < Duration::from_secs(2) {
        let out = Command::new("pw-cli").args(["info", name]).stdin(Stdio::null()).output();
        if out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(name)) {
            return Some(owner);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    close(&mut owner);
    None
}

impl BrowserRoute {
    /// Cria a saída de mentira. `None`: sem PipeWire (ou sem os programas dele).
    pub fn open() -> Option<Self> {
        let owner = fake_sink(BROWSER_SINK, "Lumen (navegador)")?;
        Some(Self { owner, wires: vec![], ear: None, count: 0 })
    }

    /// Ainda vale? (o PipeWire pode ter reiniciado)
    pub fn alive(&mut self) -> bool {
        matches!(self.owner.try_wait(), Ok(None))
    }

    /// Leva o som a estas saídas. Chame de novo de tempos em tempos: refaz o que caiu.
    pub fn apply(&mut self, legs: &[Leg]) {
        self.wires.retain_mut(|w| {
            let keep = legs.iter().any(|(s, _)| *s == w.sink) && matches!(w.child.try_wait(), Ok(None));
            if !keep {
                close(&mut w.child);
            }
            keep
        });
        for (sink, volume) in legs {
            match self.wires.iter_mut().find(|w| w.sink == *sink) {
                Some(w) if w.volume != *volume => {
                    w.volume = *volume;
                    w.tell();
                }
                Some(w) => w.settle(),
                None => {
                    self.count += 1;
                    let node = format!("lumen_nav_{}", self.count);
                    match wire(&node, sink.as_deref()) {
                        Ok(child) => self.wires.push(Wire { sink: sink.clone(), volume: *volume, node, child, born: Instant::now(), told: 0 }),
                        Err(e) => tracing::warn!("som do navegador: {e}"),
                    }
                }
            }
        }
    }

    /// Falta acertar o volume de alguma saída nova?
    pub fn settling(&self) -> bool {
        self.wires.iter().any(|w| w.told < 3)
    }

    /// Mede o som enquanto alguém olha.
    pub fn listen(&mut self) {
        let on = meter::watched();
        if let Some(e) = &mut self.ear {
            if !on || !matches!(e.try_wait(), Ok(None)) {
                close(e);
                self.ear = None;
            }
            return;
        }
        if !on {
            return;
        }
        let ear = command("pw-record")
            .args(["-P", "{ stream.capture.sink=true node.dont-reconnect=true node.name=lumen_nav_medidor }"])
            .args(["--target", BROWSER_SINK, "--rate", "8000", "--channels", "1", "--format", "s16", "-"])
            .stdout(Stdio::piped())
            .spawn();
        let Ok(mut ear) = ear else { return };
        if let Some(mut out) = ear.stdout.take() {
            let _ = std::thread::Builder::new().name("medidor".into()).spawn(move || {
                let mut buf = [0u8; 960];
                // O começo traz o cabeçalho do arquivo.
                let mut first = true;
                while out.read_exact(&mut buf).is_ok() {
                    let peak = buf.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b).unsigned_abs()).max().unwrap_or(0);
                    if !std::mem::take(&mut first) {
                        meter::put(meter::BROWSER, meter::scale(20.0 * (peak as f32 / 32768.0).log10(), 100.0));
                    }
                }
            });
        }
        self.ear = Some(ear);
    }
}

impl Wire {
    fn tell(&mut self) {
        let v = (self.volume as f32 / 100.0).powi(3);
        let _ = command("pw-cli").args(["set-param", &self.node, "Props", &format!("{{ channelVolumes: [ {v:.5}, {v:.5} ] }}")]).status();
    }

    /// Repete o volume nos primeiros segundos, até a saída existir de certeza.
    fn settle(&mut self) {
        const WHEN: [u64; 3] = [150, 500, 2000];
        if WHEN.get(self.told as usize).is_some_and(|ms| self.born.elapsed() > Duration::from_millis(*ms)) {
            self.told += 1;
            self.tell();
        }
    }
}

fn wire(node: &str, sink: Option<&str>) -> std::io::Result<Child> {
    // O PipeWire escreve os textos entre aspas; um nome de aparelho não tem aspas.
    let target = sink.map(|s| format!("target.object=\"{}\"", s.replace(['"', '\\'], ""))).unwrap_or_default();
    command("pw-loopback")
        .args(["-n", node])
        .arg(format!("--capture-props={{ node.name={node}_entrada stream.capture.sink=true target.object={BROWSER_SINK} node.dont-reconnect=true }}"))
        .arg(format!("--playback-props={{ node.name={node} node.description=\"Lumen (navegador)\" state.restore-props=false {target} }}"))
        .spawn()
}

impl Drop for BrowserRoute {
    fn drop(&mut self) {
        for w in &mut self.wires {
            close(&mut w.child);
        }
        if let Some(e) = &mut self.ear {
            close(e);
        }
        close(&mut self.owner);
    }
}
