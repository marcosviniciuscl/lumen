//! O som do computador inteiro pelo Lumen (Linux com PipeWire; tela de Som).
//!
//! Com a chave ligada, a saída padrão do sistema vira uma saída muda do Lumen (`SINK`): os
//! programas tocam nela e ninguém ouve. Cada programa é escutado separado, antes dela, e um
//! `pw-loopback` por saída escolhida leva o som até lá, no volume do programa.
//!
//! **Volta ao normal sozinho:** a saída muda some com a thread que a criou (como no `route.rs`), e
//! um vigia (`sh`, num grupo de processos só dele) devolve a saída padrão de antes quando o Lumen
//! fecha, mesmo que seja por queda.
//!
//! **Sem estouro:** o `pw-loopback` nasce em 100%. Por isso ele começa ligado à saída muda, recebe o
//! volume e só depois vai para a caixa.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufReader, Read, Write};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::route::{close, command, fake_sink, Leg};
use crate::sound::meter;

/// A saída muda que vira a padrão do computador.
pub const SINK: &str = "lumen_computador";
/// Marca os sons do próprio Lumen (`sound::own_volume`), que não entram aqui.
pub const OWN: &str = "lumen.own";

const DEFAULT: &str = "default.configured.audio.sink";

/// Um programa tocando agora.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub name: String,
    /// Medidor, de 0 a 1, já com o volume do programa.
    pub level: f32,
}

#[derive(Debug, Default, Clone)]
struct Node {
    serial: u64,
    name: String,
    class: String,
    /// Nome do programa.
    label: String,
    own: bool,
    priority: i64,
}

/// O sistema de som, como o `pw-dump` conta.
#[derive(Debug, Default)]
struct View {
    nodes: HashMap<u64, Node>,
    /// Ligações: de um som para uma saída (números do sistema).
    links: HashMap<u64, (u64, u64)>,
    /// A saída escolhida como padrão no sistema.
    chosen: Option<String>,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn number(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0)
}

impl View {
    /// Aplica um pedaço do `pw-dump -m`: o que mudou ou saiu.
    fn update(&mut self, batch: &Value) {
        for o in batch.as_array().into_iter().flatten() {
            let Some(id) = o["id"].as_u64() else { continue };
            let kind = o["type"].as_str().unwrap_or_default();
            if kind.ends_with(":Metadata") {
                if o["props"]["metadata.name"] == "default" {
                    self.defaults(&o["metadata"]);
                }
                continue;
            }
            let info = &o["info"];
            if info.is_null() {
                self.nodes.remove(&id);
                self.links.remove(&id);
            } else if kind.ends_with(":Link") {
                let end = |k: &str| info[k].as_u64();
                if let (Some(a), Some(b)) = (end("output-node-id"), end("input-node-id")) {
                    self.links.insert(id, (a, b));
                }
            } else if kind.ends_with(":Node") {
                let p = &info["props"];
                if p.is_null() {
                    continue;
                }
                let name = text(&p["node.name"]);
                let label = ["application.name", "node.description", "node.name"].iter().map(|k| text(&p[*k])).find(|t| !t.trim().is_empty());
                let own = name.starts_with("lumen_") || matches!(&p[OWN], Value::Bool(true)) || p[OWN] == "true";
                self.nodes.insert(id, Node {
                    serial: number(&p["object.serial"]) as u64,
                    class: text(&p["media.class"]),
                    label: label.unwrap_or_default().trim().to_string(),
                    own,
                    priority: number(&p["priority.session"]),
                    name,
                });
            }
        }
    }

    fn defaults(&mut self, list: &Value) {
        let get = |key: &str| {
            let m = list.as_array()?.iter().find(|m| m["key"] == key)?;
            m["value"]["name"].as_str().map(str::to_string)
        };
        // Depois da primeira vez, só vem o que mudou.
        if let Some(c) = get(DEFAULT) {
            self.chosen = Some(c);
        }
    }

    fn sinks(&self) -> impl Iterator<Item = (&u64, &Node)> {
        self.nodes.iter().filter(|(_, n)| n.class == "Audio/Sink" && !n.name.starts_with("lumen_"))
    }

    fn has(&self, sink: &str) -> bool {
        self.sinks().any(|(_, n)| n.name == sink)
    }

    /// A caixa que seria a padrão sem o Lumen: a de antes, ou a mais importante das ligadas.
    fn real(&self, before: Option<&str>) -> Option<String> {
        if let Some(b) = before.filter(|b| self.has(b)) {
            return Some(b.to_string());
        }
        self.sinks().max_by_key(|(id, n)| (n.priority, std::cmp::Reverse(**id))).map(|(_, n)| n.name.clone())
    }

    fn id_of(&self, name: &str) -> Option<u64> {
        self.nodes.iter().find(|(_, n)| n.name == name).map(|(id, _)| *id)
    }

    /// Sons de programas, e se cada um já toca na saída muda.
    fn streams(&self) -> Vec<(u64, &Node, bool)> {
        let sink = self.id_of(SINK);
        let real: BTreeSet<u64> = self.sinks().map(|(id, _)| *id).collect();
        let mut list: Vec<_> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.class == "Stream/Output/Audio" && !n.own && !n.label.is_empty())
            .filter_map(|(id, n)| {
                let to = |ok: &dyn Fn(u64) -> bool| self.links.values().any(|(a, b)| a == id && ok(*b));
                // Ainda direto numa caixa: escutar agora tocaria dobrado.
                if to(&|b| real.contains(&b)) {
                    Some((*id, n, false))
                } else {
                    to(&|b| Some(b) == sink).then_some((*id, n, true))
                }
            })
            .collect();
        list.sort_by_key(|(id, ..)| *id);
        list
    }
}

type Shared = Arc<Mutex<View>>;

fn read(v: &Shared) -> MutexGuard<'_, View> {
    v.lock().unwrap_or_else(|e| e.into_inner())
}

/// Leva um programa a uma saída.
struct Bridge {
    sink: String,
    volume: u8,
    node: String,
    child: Child,
    /// Já foi para a caixa (antes disso, toca na saída muda).
    moved: bool,
}

impl Bridge {
    fn open(node: String, serial: u64, sink: &str, volume: u8) -> std::io::Result<Self> {
        let child = command("pw-loopback")
            .args(["-n", &node])
            .arg(format!("--capture-props={{ node.name={node}_entrada target.object={serial} node.dont-reconnect=true }}"))
            .arg(format!(
                "--playback-props={{ node.name={node} node.description=\"Lumen\" state.restore-props=false state.restore-target=false target.object={SINK} }}"
            ))
            .spawn()?;
        Ok(Self { sink: sink.to_string(), volume, node, child, moved: false })
    }

    fn tell(&self) -> bool {
        let v = (self.volume as f32 / 100.0).powi(3);
        command("pw-cli")
            .args(["set-param", &self.node, "Props", &format!("{{ channelVolumes: [ {v:.5}, {v:.5} ] }}")])
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Apareceu no sistema: volume primeiro, caixa depois.
    fn settle(&mut self, view: &Shared) {
        if self.moved {
            return;
        }
        let id = {
            let v = read(view);
            // Espera a ligação: antes dela, o volume ainda pode não valer.
            v.id_of(&self.node).filter(|id| v.links.values().any(|(a, _)| a == id))
        };
        if let Some(id) = id {
            self.moved = self.tell() && metadata(&[&id.to_string(), "target.object", &self.sink, "Spa:String"]);
        }
    }
}

fn metadata(args: &[&str]) -> bool {
    command("pw-metadata").args(args).status().is_ok_and(|s| s.success())
}

/// Um som de um programa.
struct Stream {
    /// O número (`id`) volta a ser usado assim que um som acaba; este, nunca.
    serial: u64,
    label: String,
    bridges: Vec<Bridge>,
    ear: Option<Child>,
}

impl Stream {
    fn close(&mut self) {
        self.bridges.iter_mut().for_each(|b| close(&mut b.child));
        if let Some(e) = &mut self.ear {
            close(e);
        }
    }
}

type Levels = Arc<Mutex<HashMap<String, (f32, Instant)>>>;

pub struct ComputerSound {
    /// Segura a saída muda.
    owner: Child,
    monitor: Child,
    /// Devolve a saída padrão quando o Lumen fecha.
    guard: Child,
    view: Shared,
    streams: HashMap<u64, Stream>,
    levels: Levels,
    /// A saída padrão da pessoa (a que volta no fim).
    before: Option<String>,
    /// Já é a saída padrão?
    taken: bool,
    /// Sons direto numa caixa: quando foram vistos, e os que já mandamos para a saída muda.
    stray: HashMap<u64, Option<Instant>>,
    count: u32,
}

/// O vigia: guarda a última linha recebida e, quando o Lumen fecha, a aplica.
const GUARD: &str = r#"trap '' INT TERM HUP; v=
while read -r l; do v=$l; done
case "$v" in
  "") ;;
  -) pw-metadata -d 0 default.configured.audio.sink ;;
  *) pw-metadata 0 default.configured.audio.sink "{ \"name\": \"$v\" }" Spa:String:JSON ;;
esac"#;

/// Há PipeWire, com os programas dele e uma saída padrão que dê para trocar?
pub fn supported() -> bool {
    cfg!(target_os = "linux")
        && ["pw-loopback", "pw-dump", "pw-record"].iter().all(|p| command(p).arg("--version").status().is_ok_and(|s| s.success()))
        && command("pw-metadata").args(["0", DEFAULT]).status().is_ok_and(|s| s.success())
}

impl ComputerSound {
    /// Prepara tudo, sem mudar nada no computador ainda (`take`). `None`: sem PipeWire.
    pub fn open() -> Option<Self> {
        let mut owner = fake_sink(SINK, "Lumen (som do computador)")?;
        let started = Self::start();
        if started.is_none() {
            close(&mut owner);
        }
        let (mut monitor, mut guard, view) = started?;
        let t0 = Instant::now();
        while read(&view).id_of(SINK).is_none() {
            if t0.elapsed() > Duration::from_secs(3) {
                [&mut owner, &mut monitor, &mut guard].into_iter().for_each(close);
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let before = read(&view).chosen.clone().filter(|c| c != SINK);
        Some(Self {
            owner,
            monitor,
            guard,
            view,
            streams: HashMap::new(),
            levels: Levels::default(),
            before,
            taken: false,
            stray: HashMap::new(),
            count: 0,
        })
    }

    fn start() -> Option<(Child, Child, Shared)> {
        let mut monitor = command("pw-dump").args(["-m", "-N"]).stdout(Stdio::piped()).spawn().ok()?;
        let view = Shared::default();
        let (out, into) = (monitor.stdout.take()?, view.clone());
        let reader = std::thread::Builder::new().name("som-do-computador".into()).spawn(move || {
            for batch in serde_json::Deserializer::from_reader(BufReader::new(out)).into_iter::<Value>() {
                let Ok(batch) = batch else { return };
                read(&into).update(&batch);
            }
        });
        // Sem o `command`: o vigia precisa sobreviver ao Lumen.
        let guard = {
            let mut c = std::process::Command::new("sh");
            c.args(["-c", GUARD]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                c.process_group(0);
            }
            c.spawn()
        };
        match (reader, guard) {
            (Ok(_), Ok(guard)) => Some((monitor, guard, view)),
            _ => {
                close(&mut monitor);
                None
            }
        }
    }

    /// Ainda vale? (o PipeWire pode ter reiniciado)
    pub fn alive(&mut self) -> bool {
        matches!(self.owner.try_wait(), Ok(None)) && matches!(self.monitor.try_wait(), Ok(None))
    }

    /// As caixas ligadas (nomes no PipeWire).
    pub fn outputs(&self) -> Vec<String> {
        let mut l: Vec<String> = read(&self.view).sinks().map(|(_, n)| n.name.clone()).collect();
        l.sort();
        l
    }

    /// A caixa que o sistema usaria sem o Lumen.
    pub fn real_default(&self) -> Option<String> {
        read(&self.view).real(self.before.as_deref())
    }

    /// Vira a saída padrão. Antes, ponha os sons do Lumen direto na caixa (`real_default`).
    pub fn take(&mut self) {
        self.remember();
        self.taken = self.make_default();
    }

    fn make_default(&self) -> bool {
        metadata(&["0", DEFAULT, &format!("{{ \"name\": \"{SINK}\" }}"), "Spa:String:JSON"])
    }

    /// Conta ao vigia o que devolver.
    fn remember(&mut self) {
        let line = self.before.as_deref().unwrap_or("-").replace(['"', '\\', '\n'], "");
        if let Some(i) = self.guard.stdin.as_mut() {
            let _ = writeln!(i, "{line}").and_then(|()| i.flush());
        }
    }

    /// Cuida dos programas. `legs`: para onde vai um programa, pelo nome (saída e volume em %, já
    /// com o do programa). Chame várias vezes por segundo: é aqui que um programa novo aparece.
    pub fn apply(&mut self, legs: impl Fn(&str) -> Vec<Leg>) {
        if !self.taken {
            return;
        }
        let (chosen, now, stray) = {
            let v = read(&self.view);
            let all = v.streams();
            let now: BTreeMap<u64, (u64, String)> = all.iter().filter(|(.., ok)| *ok).map(|(id, n, _)| (*id, (n.serial, n.label.clone()))).collect();
            let stray: Vec<u64> = all.iter().filter(|(.., ok)| !ok).map(|(id, ..)| *id).collect();
            (v.chosen.clone(), now, stray)
        };
        // Trocou a saída nas configurações do sistema: vale como a caixa padrão, e o som continua
        // passando por aqui.
        if let Some(c) = chosen.filter(|c| c != SINK) {
            self.before = Some(c);
            self.remember();
            self.make_default();
        }
        // Programa preso a uma caixa (escolhida nele ou lembrada pelo sistema).
        self.stray.retain(|id, _| stray.contains(id) || now.contains_key(id));
        for id in stray {
            match self.stray.entry(id).or_insert_with(|| Some(Instant::now())) {
                Some(t) if t.elapsed() > Duration::from_millis(400) => {
                    metadata(&[&id.to_string(), "target.object", SINK, "Spa:String"]);
                    self.stray.insert(id, None);
                }
                _ => {}
            }
        }

        self.streams.retain(|id, s| {
            let keep = now.get(id).is_some_and(|(serial, _)| *serial == s.serial);
            if !keep {
                s.close();
            }
            keep
        });
        for (id, (serial, label)) in now {
            let want = legs(&label);
            let s = self.streams.entry(id).or_insert_with(|| Stream { serial, label: label.clone(), bridges: vec![], ear: None });
            s.label = label;
            s.bridges.retain_mut(|b| {
                let keep = want.iter().any(|(s, _)| s.as_deref() == Some(&b.sink)) && matches!(b.child.try_wait(), Ok(None));
                if !keep {
                    close(&mut b.child);
                }
                keep
            });
            for (sink, volume) in want {
                let Some(sink) = sink else { continue };
                match s.bridges.iter_mut().find(|b| b.sink == sink) {
                    Some(b) => {
                        if b.volume != volume {
                            b.volume = volume;
                            if b.moved {
                                b.tell();
                            }
                        }
                        b.settle(&self.view);
                    }
                    None => {
                        self.count += 1;
                        match Bridge::open(format!("lumen_prog_{}", self.count), serial, &sink, volume) {
                            Ok(b) => s.bridges.push(b),
                            Err(e) => tracing::warn!("som do computador: {e}"),
                        }
                    }
                }
            }
        }
    }

    /// Mede cada programa enquanto alguém olha.
    pub fn listen(&mut self) {
        let on = meter::watched();
        for (id, s) in &mut self.streams {
            if let Some(e) = &mut s.ear {
                if !on || !matches!(e.try_wait(), Ok(None)) {
                    close(e);
                    s.ear = None;
                }
                continue;
            }
            let Some(serial) = read(&self.view).nodes.get(id).map(|n| n.serial).filter(|_| on) else { continue };
            let ear = command("pw-record")
                .args(["-P", "{ node.dont-reconnect=true node.name=lumen_prog_medidor }", "--target", &serial.to_string()])
                .args(["--rate", "8000", "--channels", "1", "--format", "s16", "-"])
                .stdout(Stdio::piped())
                .spawn();
            let Ok(mut ear) = ear else { continue };
            if let Some(mut out) = ear.stdout.take() {
                let (levels, label) = (self.levels.clone(), s.label.clone());
                let _ = std::thread::Builder::new().name("medidor".into()).spawn(move || {
                    let mut buf = [0u8; 960];
                    // O começo traz o cabeçalho do arquivo.
                    let _ = out.read_exact(&mut buf);
                    while out.read_exact(&mut buf).is_ok() {
                        let peak = buf.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b).unsigned_abs()).max().unwrap_or(0);
                        let db = 20.0 * (peak as f32 / 32768.0).log10();
                        let mut l = levels.lock().unwrap_or_else(|e| e.into_inner());
                        let old = l.get(&label).filter(|(_, t)| t.elapsed() < Duration::from_millis(50)).map_or(f32::MIN, |(d, _)| *d);
                        l.insert(label.clone(), (db.max(old), Instant::now()));
                    }
                });
            }
            s.ear = Some(ear);
        }
    }

    /// Os programas abertos no som, em ordem. `volume`: o de cada um, em %.
    pub fn programs(&self, volume: impl Fn(&str) -> u8) -> Vec<Program> {
        let names: BTreeSet<&str> = self.streams.values().map(|s| s.label.as_str()).collect();
        let levels = self.levels.lock().unwrap_or_else(|e| e.into_inner());
        names
            .into_iter()
            .map(|n| {
                let db = levels.get(n).filter(|(_, t)| t.elapsed() < Duration::from_millis(350)).map_or(f32::NEG_INFINITY, |(d, _)| *d);
                Program { name: n.to_string(), level: meter::scale(db, volume(n) as f32) }
            })
            .collect()
    }
}

impl Drop for ComputerSound {
    fn drop(&mut self) {
        // Primeiro a saída padrão volta (o vigia sai sozinho ao fechar a entrada dele); depois somem
        // as pontes e a saída muda. Ao contrário, um programa ficaria um instante sem saída.
        drop(self.guard.stdin.take());
        let _ = self.guard.wait();
        for (id, _) in self.stray.iter().filter(|(_, t)| t.is_none()) {
            metadata(&["-d", &id.to_string(), "target.object"]);
        }
        self.streams.values_mut().for_each(Stream::close);
        close(&mut self.monitor);
        close(&mut self.owner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: u64, class: &str, name: &str, app: &str, more: Value) -> Value {
        let mut p = json!({ "object.serial": id + 100, "media.class": class, "node.name": name, "application.name": app });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({ "id": id, "type": "PipeWire:Interface:Node", "info": { "props": p } })
    }

    fn link(id: u64, a: u64, b: u64) -> Value {
        json!({ "id": id, "type": "PipeWire:Interface:Link", "info": { "output-node-id": a, "input-node-id": b } })
    }

    #[test]
    fn only_other_programs_in_the_silent_output_are_heard() {
        let mut v = View::default();
        v.update(&json!([
            node(1, "Audio/Sink", "mesa", "", json!({ "priority.session": 1009 })),
            node(2, "Audio/Sink", "usb", "", json!({ "priority.session": "1100" })),
            node(3, "Audio/Sink", SINK, "", json!({ "priority.session": 1 })),
            node(4, "Stream/Output/Audio", "chrome", "Google Chrome", json!({})),
            node(5, "Stream/Output/Audio", "mpv", "mpv", json!({ "lumen.own": true })),
            node(6, "Stream/Output/Audio", "vlc", "VLC", json!({})),
            node(7, "Stream/Output/Audio", "novo", "Novo", json!({})),
            link(20, 4, 3), link(21, 5, 1), link(22, 6, 1),
            { "id": 30, "type": "PipeWire:Interface:Metadata", "props": { "metadata.name": "default" },
              "metadata": [{ "subject": 0, "key": DEFAULT, "value": { "name": "mesa" } }] },
        ]));
        let s: Vec<_> = v.streams().into_iter().map(|(id, n, ok)| (id, n.label.clone(), ok)).collect();
        assert_eq!(s, [(4, "Google Chrome".into(), true), (6, "VLC".into(), false)]);
        assert_eq!(v.chosen.as_deref(), Some("mesa"));
        // A de antes vale enquanto está ligada; sem ela, a mais importante (nunca a do Lumen).
        assert_eq!(v.real(Some("mesa")).as_deref(), Some("mesa"));
        assert_eq!(v.real(Some("sumiu")).as_deref(), Some("usb"));
        v.update(&json!([{ "id": 2, "info": null }, { "id": 4, "info": null }]));
        assert_eq!(v.real(None).as_deref(), Some("mesa"));
        assert_eq!(v.streams().len(), 1);
    }
}
