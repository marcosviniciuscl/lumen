//! Vídeo que fica no celular: o computador o lê pelo Wi-Fi, sem guardar o arquivo.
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

static LINKS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);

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

/// O que o player abre: o arquivo da pasta de mídia ou o endereço no celular.
pub fn path(dir: &Path, file: &str) -> String {
    url(file).unwrap_or_else(|| dir.join(file).to_string_lossy().into_owned())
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
