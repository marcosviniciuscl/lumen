//! Controle MIDI (pedaleira, teclado, mesa de som) para passar slides.
//!
//! No Linux lê direto os aparelhos MIDI do sistema (`/dev/snd/midiC*D*`),
//! sem biblioteca extra. No Windows a interface usa o Web MIDI do WebView2,
//! então aqui não há nada a fazer.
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
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Default)]
pub struct Parser {
    status: u8,
    data: Vec<u8>,
    /// Último valor de cada controle (pedal conta só ao apertar).
    cc: std::collections::HashMap<(u8, u8), u8>,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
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

#[cfg(not(target_os = "linux"))]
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
