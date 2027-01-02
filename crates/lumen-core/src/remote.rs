//! Mídia projetada direto do celular, sem entrar na biblioteca.
//!
//! **Vídeo:** fica no celular e o computador o lê pelo Wi-Fi. **Foto e música** são pequenas: o
//! celular manda uma cópia passageira (`celular-…`), apagada depois.
//!
//! No estado ele é uma mídia como outra (todos veem e controlam igual), com o nome `celular:…` no
//! lugar do arquivo. O endereço de verdade fica aqui; as telas pela rede chegam nele por `/media/`.

use std::net::IpAddr;
use std::path::Path;
use std::sync::Mutex;

use crate::engine::now_ms;

const PREFIX: &str = "celular:";
/// Endereços guardados (um pedido pode esperar a aprovação do operador).
const KEEP: usize = 32;
/// Sem notícia por este tempo, o vídeo não está mais esperando a rede.
const FRESH_MS: u64 = 700;

/// Começo do nome das cópias passageiras de foto e música na pasta de mídia.
pub const TEMP_PREFIX: &str = "celular-";
/// Cópias passageiras guardadas de uma vez (a mais nova pode estar no ar).
const KEEP_TEMP: usize = 20;

static LINKS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
/// Cópia sendo guardada: (nome, endereço neste computador, quanto já chegou em milésimos).
static COPIES: Mutex<Vec<(String, String, u16)>> = Mutex::new(vec![]);
static TEMP: Mutex<Vec<String>> = Mutex::new(vec![]);

/// Anota uma cópia passageira que chegou; devolve a que já pode ser apagada.
pub fn keep_temp(file: &str) -> Option<String> {
    let mut temp = TEMP.lock().ok()?;
    temp.push(file.to_string());
    (temp.len() > KEEP_TEMP).then(|| temp.remove(0))
}

/// Cópia passageira que este programa recebeu (a única que `ShowRemote` aceita).
pub fn is_temp(file: &str) -> bool {
    TEMP.lock().is_ok_and(|t| t.iter().any(|f| f == file))
}

/// O player que toca o vídeo espera a rede.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wait {
    /// Onde ele parou.
    pub position_ms: u64,
    /// `Playback::at_ms` que ele seguia: o comando que veio depois disso vale mais.
    pub at_ms: u64,
    since: u64,
    told: u64,
}

static WAIT: Mutex<Option<Wait>> = Mutex::new(None);

pub fn is_remote(file: &str) -> bool {
    file.starts_with(PREFIX)
}

/// Guarda o endereço e devolve o nome que vai no estado. `source` vem do celular como
/// `:porta/caminho`: o computador só lê do próprio aparelho que pediu (`ip`).
pub fn register(ip: IpAddr, source: &str) -> Option<String> {
    let (port, path) = source.strip_prefix(':')?.split_once('/')?;
    let port: u16 = port.parse().ok().filter(|p| *p >= 1024)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_');
    if path.is_empty() || path.len() > 200 || !path.chars().all(plain) {
        return None;
    }
    let url = format!("http://{}/{path}", std::net::SocketAddr::new(ip.to_canonical(), port));
    let file = format!("{PREFIX}{}", uuid::Uuid::new_v4().simple());
    let mut links = LINKS.lock().ok()?;
    if links.len() >= KEEP {
        links.remove(0);
    }
    links.push((file.clone(), url));
    Some(file)
}

pub fn url(file: &str) -> Option<String> {
    LINKS.lock().ok()?.iter().find(|(f, _)| f == file).map(|(_, u)| u.clone())
}

/// O computador está guardando uma cópia: o player lê por `local`, que entrega o que já chegou.
pub fn set_local(file: &str, local: String) {
    if let Ok(mut c) = COPIES.lock() {
        if c.len() >= KEEP {
            c.remove(0);
        }
        c.push((file.to_string(), local, 0));
    }
}

pub fn set_loaded(file: &str, permille: u16) {
    if let Ok(mut c) = COPIES.lock() {
        if let Some(c) = c.iter_mut().find(|c| c.0 == file) {
            c.2 = permille.min(1000);
        }
    }
}

/// Quanto da cópia já chegou (milésimos), se houver cópia.
pub fn loaded(file: &str) -> Option<u16> {
    COPIES.lock().ok()?.iter().find(|c| c.0 == file).map(|c| c.2)
}

fn local(file: &str) -> Option<String> {
    COPIES.lock().ok()?.iter().find(|c| c.0 == file).map(|c| c.1.clone())
}

/// O que o player abre: o arquivo da pasta de mídia, a cópia que está chegando ou o endereço no celular.
pub fn path(dir: &Path, file: &str) -> String {
    local(file).or_else(|| url(file)).unwrap_or_else(|| dir.join(file).to_string_lossy().into_owned())
}

/// O player conta que está esperando a rede (repita enquanto durar).
pub fn waiting(position_ms: u64, at_ms: u64) {
    let now = now_ms();
    if let Ok(mut w) = WAIT.lock() {
        let since = w.filter(|w| now.saturating_sub(w.told) < FRESH_MS).map_or(now, |w| w.since);
        *w = Some(Wait { position_ms, at_ms, since, told: now });
    }
}

/// A espera de agora, se houver.
pub fn wait(now: u64) -> Option<Wait> {
    (*WAIT.lock().ok()?).filter(|w| now.saturating_sub(w.told) < FRESH_MS)
}

impl Wait {
    pub fn lasted_ms(&self, now: u64) -> u64 {
        now.saturating_sub(self.since)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reads_from_the_phone_that_asked() {
        let ip: IpAddr = "::ffff:192.168.0.7".parse().unwrap();
        let f = register(ip, ":40123/v/abc123").unwrap();
        assert!(is_remote(&f) && !f.contains("abc123"), "no estado vai só o nome");
        assert_eq!(path(Path::new("/midia"), &f), "http://192.168.0.7:40123/v/abc123");
        assert_eq!(path(Path::new("/midia"), "a.mp4"), Path::new("/midia").join("a.mp4").to_string_lossy());
        for bad in ["http://10.0.0.1/x", "10.0.0.1:8080/x", ":80/x", ":40123/", ":40123/a?b=1", ":40123/../x", ":9999999/x"] {
            assert_eq!(register(ip, bad), None, "{bad}");
        }
    }
}
