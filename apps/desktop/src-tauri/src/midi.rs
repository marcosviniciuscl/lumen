//! Controle MIDI (pedaleira, teclado, mesa de som) para passar slides.
//!
//! No Linux lê direto os aparelhos MIDI do sistema (`/dev/snd/midiC*D*`),
//! sem biblioteca extra. No Windows, pela `winmm` do sistema: o Web MIDI do
//! WebView2 pergunta (em inglês) se pode, a cada abertura.
//!
//! Cada mensagem vira um texto ("note:1:60", "cc:1:64", "pc:1:5") que a
//! interface liga a uma ação em Configurações › Atalhos e MIDI.

use serde::Serialize;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MidiDevice {
    pub id: String,
    pub name: String,
}

/// Aparelhos MIDI ligados agora.
#[tauri::command]
pub fn midi_devices() -> Vec<MidiDevice> {
    imp::devices()
}

pub fn start(app: &AppHandle) {
    imp::start(app);
}

/// Decodifica bytes MIDI crus. Guarda o "running status" entre chamadas.
#[derive(Default)]
pub struct Parser {
    status: u8,
    data: Vec<u8>,
    /// Último valor de cada controle (pedal conta só ao apertar).
    cc: std::collections::HashMap<(u8, u8), u8>,
}

impl Parser {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut out = vec![];
        for &b in bytes {
            if b >= 0xF8 {
                continue; // relógio e afins
            }
            if b & 0x80 != 0 {
                self.status = if b < 0xF0 { b } else { 0 };
                self.data.clear();
                continue;
            }
            if self.status == 0 {
                continue;
            }
            self.data.push(b);
            let kind = self.status & 0xF0;
            let ch = (self.status & 0x0F) + 1;
            let need = if kind == 0xC0 || kind == 0xD0 { 1 } else { 2 };
            if self.data.len() < need {
                continue;
            }
            match kind {
                0x90 if self.data[1] > 0 => out.push(format!("note:{ch}:{}", self.data[0])),
                0xB0 => {
                    let (num, val) = (self.data[0], self.data[1]);
                    let before = self.cc.insert((ch, num), val).unwrap_or(0);
                    if val >= 64 && before < 64 {
                        out.push(format!("cc:{ch}:{num}"));
                    }
                }
                0xC0 => out.push(format!("pc:{ch}:{}", self.data[0])),
                _ => {}
            }
            self.data.clear();
        }
        out
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{MidiDevice, Parser};
    use std::{collections::HashSet, io::Read, sync::Mutex, time::Duration};
    use tauri::{AppHandle, Emitter};

    static OPEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);

    pub fn devices() -> Vec<MidiDevice> {
        let mut list: Vec<MidiDevice> = std::fs::read_dir("/dev/snd")
            .map(|r| {
                r.flatten()
                    .filter_map(|e| {
                        let id = e.file_name().to_string_lossy().into_owned();
                        let rest = id.strip_prefix("midiC")?;
                        let (card, dev) = rest.split_once('D')?;
                        let card_name = std::fs::read_to_string(format!("/proc/asound/card{card}/id")).unwrap_or_default();
                        let name = match card_name.trim() {
                            "" => format!("MIDI {card}"),
                            n if dev == "0" => n.to_string(),
                            n => format!("{n} ({dev})"),
                        };
                        Some(MidiDevice { id, name })
                    })
                    .collect()
            })
            .unwrap_or_default();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list
    }

    pub fn start(app: &AppHandle) {
        let app = app.clone();
        std::thread::Builder::new()
            .name("lumen-midi".into())
            .spawn(move || loop {
                for d in devices() {
                    let fresh = OPEN.lock().map(|mut o| o.get_or_insert_with(HashSet::new).insert(d.id.clone())).unwrap_or(false);
                    if fresh {
                        listen(app.clone(), d);
                    }
                }
                // Aparelho novo ligado: aparece em alguns segundos.
                std::thread::sleep(Duration::from_secs(3));
            })
            .ok();
    }

    fn listen(app: AppHandle, d: MidiDevice) {
        std::thread::Builder::new()
            .name(format!("lumen-midi-{}", d.id))
            .spawn(move || {
                match std::fs::File::open(format!("/dev/snd/{}", d.id)) {
                    Ok(mut f) => {
                        tracing::info!("MIDI: {}", d.name);
                        let mut p = Parser::default();
                        let mut buf = [0u8; 256];
                        while let Ok(n) = f.read(&mut buf) {
                            if n == 0 {
                                break;
                            }
                            for message in p.feed(&buf[..n]) {
                                let _ = app.emit("midi", serde_json::json!({ "device": d.name, "message": message }));
                            }
                        }
                        tracing::info!("MIDI desconectado: {}", d.name);
                    }
                    Err(e) => tracing::debug!("MIDI {}: {e}", d.id),
                }
                // Pode ser aberto de novo quando voltar.
                std::thread::sleep(Duration::from_secs(2));
                if let Ok(mut o) = OPEN.lock() {
                    if let Some(set) = o.as_mut() {
                        set.remove(&d.id);
                    }
                }
            })
            .ok();
    }
}

#[cfg(windows)]
mod imp {
    use super::{MidiDevice, Parser};
    use std::{collections::HashMap, sync::mpsc, time::Duration, time::Instant};
    use tauri::{AppHandle, Emitter};
    use windows::Win32::Media::Audio::{midiInClose, midiInGetDevCapsW, midiInGetNumDevs, midiInOpen, midiInReset, midiInStart, CALLBACK_FUNCTION, HMIDIIN, MIDIINCAPSW};
    use windows::Win32::Media::{MM_MIM_CLOSE, MM_MIM_DATA};

    /// O que o Windows avisa: os 3 bytes de uma mensagem, ou `None` se o aparelho fechou.
    type Event = (String, Option<[u8; 3]>);

    /// O que a função de aviso recebe de volta (fica na memória enquanto o aparelho está aberto).
    struct Ear {
        name: String,
        tx: mpsc::Sender<Event>,
    }

    struct Open {
        handle: HMIDIIN,
        ear: *mut Ear,
        parser: Parser,
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: aberto em `open` e fechado só aqui; depois do `midiInClose` o Windows não
            // chama mais a função, e a memória dela pode sair.
            unsafe {
                let _ = midiInReset(self.handle);
                // Se não fechou, a memória fica: melhor que um aviso cair no vazio.
                if midiInClose(self.handle) == 0 {
                    drop(Box::from_raw(self.ear));
                }
            }
        }
    }

    unsafe extern "system" fn heard(_h: HMIDIIN, msg: u32, ear: usize, p1: usize, _p2: usize) {
        // SAFETY: `ear` é o `Ear` passado ao abrir, vivo até o aparelho fechar.
        let ear = unsafe { &*(ear as *const Ear) };
        let what = match msg {
            MM_MIM_DATA => Some([p1 as u8, (p1 >> 8) as u8, (p1 >> 16) as u8]),
            MM_MIM_CLOSE => None,
            _ => return,
        };
        let _ = ear.tx.send((ear.name.clone(), what));
    }

    /// Aparelhos ligados, na ordem do Windows. Dois iguais: o segundo leva "(2)".
    pub fn devices() -> Vec<MidiDevice> {
        let mut list: Vec<MidiDevice> = vec![];
        // SAFETY: a estrutura é do tamanho informado.
        for i in 0..unsafe { midiInGetNumDevs() } {
            let mut caps = MIDIINCAPSW::default();
            let ok = unsafe { midiInGetDevCapsW(i as usize, &mut caps, size_of::<MIDIINCAPSW>() as u32) } == 0;
            let raw = caps.szPname;
            let text = String::from_utf16_lossy(&raw[..raw.iter().position(|c| *c == 0).unwrap_or(raw.len())]);
            let base = if ok && !text.trim().is_empty() { text.trim().to_string() } else { format!("MIDI {}", i + 1) };
            let mut name = base.clone();
            let mut n = 2;
            while list.iter().any(|d| d.name == name) {
                name = format!("{base} ({n})");
                n += 1;
            }
            list.push(MidiDevice { id: name.clone(), name });
        }
        list
    }

    fn open(index: u32, name: &str, tx: &mpsc::Sender<Event>) -> Option<Open> {
        let ear = Box::into_raw(Box::new(Ear { name: name.to_string(), tx: tx.clone() }));
        let mut handle = HMIDIIN::default();
        // SAFETY: `heard` tem a forma que o Windows pede, e `ear` vive até o `Drop` de `Open`.
        unsafe {
            let code = midiInOpen(&mut handle, index, Some(heard as *const () as usize), Some(ear as usize), CALLBACK_FUNCTION);
            if code != 0 {
                drop(Box::from_raw(ear));
                tracing::debug!("MIDI {name}: não abriu ({code})");
                return None;
            }
            let open = Open { handle, ear, parser: Parser::default() };
            (midiInStart(handle) == 0).then_some(open)
        }
    }

    pub fn start(app: &AppHandle) {
        let app = app.clone();
        std::thread::Builder::new()
            .name("lumen-midi".into())
            .spawn(move || {
                let (tx, rx) = mpsc::channel::<Event>();
                let mut opened: HashMap<String, Open> = HashMap::new();
                loop {
                    // Aparelho novo, ou que saiu: percebe em alguns segundos.
                    let now = devices();
                    opened.retain(|name, _| now.iter().any(|d| d.name == *name));
                    for (i, d) in now.iter().enumerate() {
                        if !opened.contains_key(&d.name) {
                            if let Some(o) = open(i as u32, &d.name, &tx) {
                                tracing::info!("MIDI: {}", d.name);
                                opened.insert(d.name.clone(), o);
                            }
                        }
                    }
                    let until = Instant::now() + Duration::from_secs(3);
                    while let Ok((name, what)) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                        let Some(bytes) = what else {
                            opened.remove(&name);
                            continue;
                        };
                        let Some(o) = opened.get_mut(&name) else { continue };
                        // Programa e pressão só usam 2 bytes; o terceiro viria como lixo.
                        let used = if matches!(bytes[0] & 0xF0, 0xC0 | 0xD0) { 2 } else { 3 };
                        for message in o.parser.feed(&bytes[..used]) {
                            let _ = app.emit("midi", serde_json::json!({ "device": name, "message": message }));
                        }
                    }
                }
            })
            .ok();
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod imp {
    use super::MidiDevice;
    use tauri::AppHandle;

    pub fn devices() -> Vec<MidiDevice> {
        vec![]
    }

    pub fn start(_app: &AppHandle) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_notes_pedals_and_programs() {
        let mut p = Parser::default();
        // Nota 60 no canal 1, depois "running status" com a 62; soltar não conta.
        assert_eq!(p.feed(&[0x90, 60, 100, 62, 90, 62, 0]), vec!["note:1:60", "note:1:62"]);
        // Pedal (CC 64) só ao apertar.
        assert_eq!(p.feed(&[0xB1, 64, 127]), vec!["cc:2:64"]);
        assert!(p.feed(&[0xB1, 64, 127]).is_empty());
        assert!(p.feed(&[0xB1, 64, 0]).is_empty());
        assert_eq!(p.feed(&[0xB1, 64, 127]), vec!["cc:2:64"]);
        // Troca de programa, com relógio no meio.
        assert_eq!(p.feed(&[0xC0, 0xF8, 5]), vec!["pc:1:5"]);
    }
}
