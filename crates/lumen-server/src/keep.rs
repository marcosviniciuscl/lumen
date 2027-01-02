//! Guardar o que é projetado direto do celular: o computador baixa o arquivo **uma vez** e o player
//! lê daqui o que já chegou (`/phone/{id}`). O que ele pede lá na frente (o índice no fim de um MP4,
//! um avanço) vem direto do celular, só aquele pedaço. Completo, entra na Mídia.

use std::collections::HashMap;
use std::io::SeekFrom;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use lumen_core::{media, Command, MediaKind};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

use crate::{phone_get, AppState, MAX_UPLOAD};

pub(crate) type Copies = Arc<Mutex<HashMap<String, Arc<Copy>>>>;

/// Até aqui na frente do que já chegou, espera a cópia; além disso, pede o pedaço ao celular.
const NEAR: u64 = 2 * 1024 * 1024;
const CHUNK: u64 = 64 * 1024;
/// Sem receber nada por este tempo, a resposta cai (o player abre de novo).
const STALL: Duration = Duration::from_secs(8);
/// Tentativas seguidas sem receber nada antes de desistir da cópia.
const TRIES: u32 = 40;

pub(crate) struct Copy {
    /// Nome no estado (`celular:<id>`).
    file: String,
    url: String,
    dir: PathBuf,
    ext: String,
    name: String,
    kind: MediaKind,
    total: AtomicU64,
    have: AtomicU64,
    done: Mutex<Option<PathBuf>>,
    failed: AtomicBool,
}

impl Copy {
    fn id(&self) -> &str {
        self.file.split_once(':').map_or("", |(_, id)| id)
    }

    fn partial(&self) -> PathBuf {
        self.dir.join(format!("{}parcial-{}.{}", lumen_core::remote::TEMP_PREFIX, self.id(), self.ext))
    }

    fn path(&self) -> PathBuf {
        self.done.lock().ok().and_then(|d| d.clone()).unwrap_or_else(|| self.partial())
    }
}

impl AppState {
    fn keeps(&self) -> bool {
        lumen_core::GeneralSettings::load(&self.engine.db()).map(|g| g.keep_phone_media).unwrap_or(true)
    }

    /// Vídeo ou música que o celular vai projetar: se é para guardar, o player passa a ler por aqui.
    pub(crate) fn prepare_copy(&self, cmd: &Command) -> Option<Arc<Copy>> {
        let Command::ShowRemote { kind: kind @ (MediaKind::Video | MediaKind::Audio), source, name, .. } = cmd else {
            return None;
        };
        let url = lumen_core::remote::url(source)?;
        // O app põe o formato no fim do caminho; os antigos não, e aí não há o que guardar.
        let ext = url.rsplit('/').next()?.to_string();
        if !self.keeps() || MediaKind::from_path(&format!("x.{ext}")) != Some(*kind) {
            return None;
        }
        let copy = Arc::new(Copy {
            file: source.clone(),
            url,
            dir: self.media_dir.clone()?,
            ext,
            name: name.clone(),
            kind: *kind,
            total: AtomicU64::new(0),
            have: AtomicU64::new(0),
            done: Mutex::new(None),
            failed: AtomicBool::new(false),
        });
        self.copies.lock().ok()?.insert(copy.id().to_string(), copy.clone());
        lumen_core::remote::set_local(source, format!("http://127.0.0.1:{}/phone/{}", self.port, copy.id()));
        Some(copy)
    }

    pub(crate) fn start_copy(&self, copy: Arc<Copy>) {
        let st = self.clone();
        tokio::spawn(async move {
            if let Err(e) = fetch(&copy).await {
                tracing::warn!("cópia de “{}” do celular não terminou: {e}", copy.name);
                copy.failed.store(true, Relaxed);
                let _ = tokio::fs::remove_file(copy.partial()).await;
                return;
            }
            st.add_copy(&copy);
        });
    }

    /// A cópia chegou inteira: entra na Mídia.
    fn add_copy(&self, copy: &Copy) {
        let total = copy.total.load(Relaxed);
        let file = format!("{}.{}", uuid::Uuid::new_v4().simple(), copy.ext);
        let path = copy.dir.join(&file);
        if let Ok(mut done) = copy.done.lock() {
            if let Err(e) = std::fs::rename(copy.partial(), &path) {
                return tracing::warn!("não consegui guardar “{}”: {e}", copy.name);
            }
            *done = Some(path.clone());
        }
        // Outra cópia do mesmo arquivo terminou antes: esta só serve ao que está tocando.
        if self.engine.db().find_media(copy.kind, &copy.name, total).ok().flatten().is_none() {
            self.add_to_library(copy.kind, &copy.name, &file, total);
        }
    }

    fn add_to_library(&self, kind: MediaKind, name: &str, file: &str, size: u64) {
        let added = {
            let db = self.engine.db();
            db.add_media(kind, name, file, size, false)
        };
        match added {
            Ok(item) => {
                if let Err(e) = media::mark_from_phone(&self.engine.db(), item.id, lumen_core::engine::now_ms()) {
                    tracing::warn!("{e}");
                }
                if let Some(cb) = &self.on_upload {
                    cb(&item);
                }
            }
            Err(e) => tracing::warn!("não consegui pôr “{name}” na Mídia: {e}"),
        }
    }

    /// A foto que o celular projetou e o computador já buscou: guarda também uma na Mídia.
    pub(crate) fn keep_photo(&self, cmd: &Command) {
        let Command::ShowRemote { kind: MediaKind::Image, source, name, .. } = cmd else { return };
        let (Some(dir), false, true) = (&self.media_dir, source.is_empty(), self.keeps()) else { return };
        let ext = source.rsplit('.').next().unwrap_or("jpg");
        let file = format!("{}.{ext}", uuid::Uuid::new_v4().simple());
        match std::fs::copy(dir.join(source), dir.join(&file)) {
            Ok(size) if self.engine.db().find_media(MediaKind::Image, name, size).ok().flatten().is_none() => {
                self.add_to_library(MediaKind::Image, name, &file, size)
            }
            Ok(_) => {
                let _ = std::fs::remove_file(dir.join(&file));
            }
            Err(e) => tracing::warn!("não consegui guardar a foto “{name}”: {e}"),
        }
    }
}

/// Baixa o arquivo inteiro, continuando de onde parou se a rede falhar.
async fn fetch(copy: &Copy) -> std::io::Result<()> {
    let bad = |m: &str| std::io::Error::other(m.to_string());
    let mut out = tokio::fs::File::create(copy.partial()).await?;
    let mut buf = vec![0u8; CHUNK as usize];
    let mut tries = 0;
    loop {
        let have = copy.have.load(Relaxed);
        let total = copy.total.load(Relaxed);
        if total > 0 && have >= total {
            return Ok(());
        }
        let opened = tokio::time::timeout(STALL, phone_get(&copy.url, have)).await;
        if let Ok(Ok((mut sock, left))) = opened {
            if total == 0 {
                if !(1..=MAX_UPLOAD).contains(&left) {
                    return Err(bad("tamanho"));
                }
                copy.total.store(left, Relaxed);
            }
            let total = copy.total.load(Relaxed);
            while let Ok(Ok(n @ 1..)) = tokio::time::timeout(STALL, sock.read(&mut buf)).await {
                let have = copy.have.load(Relaxed);
                let n = (n as u64).min(total - have);
                // Erro de disco encerra a cópia (cheio, por exemplo).
                out.write_all(&buf[..n as usize]).await?;
                out.flush().await?;
                copy.have.store(have + n, Relaxed);
                lumen_core::remote::set_loaded(&copy.file, ((have + n) * 1000 / total) as u16);
                tries = 0;
                if have + n >= total {
                    return Ok(());
                }
            }
        }
        tries += 1;
        if tries > TRIES {
            return Err(bad("o celular não respondeu mais"));
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

struct Feed {
    copy: Arc<Copy>,
    pos: u64,
    end: u64,
    file: Option<tokio::fs::File>,
    phone: Option<tokio::io::BufReader<tokio::net::TcpStream>>,
}

impl Feed {
    async fn next(&mut self) -> std::io::Result<Bytes> {
        let started = Instant::now();
        loop {
            let have = self.copy.have.load(Relaxed);
            let want = CHUNK.min(self.end - self.pos);
            if self.pos < have {
                self.phone = None;
                if self.file.is_none() {
                    self.file = Some(tokio::fs::File::open(self.copy.path()).await?);
                }
                let f = self.file.as_mut().ok_or_else(|| std::io::Error::other("arquivo"))?;
                f.seek(SeekFrom::Start(self.pos)).await?;
                let mut buf = vec![0; want.min(have - self.pos) as usize];
                f.read_exact(&mut buf).await?;
                self.pos += buf.len() as u64;
                return Ok(buf.into());
            }
            if self.pos - have < NEAR && !self.copy.failed.load(Relaxed) {
                self.phone = None;
                if started.elapsed() > STALL {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
                tokio::time::sleep(Duration::from_millis(40)).await;
                continue;
            }
            if self.phone.is_none() {
                let open = tokio::time::timeout(STALL, phone_get(&self.copy.url, self.pos)).await?;
                self.phone = Some(open?.0);
            }
            let sock = self.phone.as_mut().ok_or_else(|| std::io::Error::other("celular"))?;
            let mut buf = vec![0; want as usize];
            let n = tokio::time::timeout(STALL, sock.read(&mut buf)).await??;
            if n == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            buf.truncate(n);
            self.pos += n as u64;
            return Ok(buf.into());
        }
    }
}

/// `GET /phone/{id}`: só para o player deste computador, com `Range`.
pub(crate) async fn serve(
    State(st): State<AppState>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let copy = st.copies.lock().ok().and_then(|c| c.get(&id).cloned());
    let Some(copy) = copy.filter(|_| from.ip().to_canonical().is_loopback()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let started = Instant::now();
    while copy.total.load(Relaxed) == 0 {
        if started.elapsed() > STALL || copy.failed.load(Relaxed) {
            return StatusCode::BAD_GATEWAY.into_response();
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    let total = copy.total.load(Relaxed);
    let range = headers.get(header::RANGE).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("bytes="));
    let (mut from, mut end) = (0, total);
    if let Some((a, b)) = range.and_then(|r| r.split_once('-')) {
        from = a.parse().unwrap_or(0);
        end = b.parse::<u64>().map_or(total, |b| total.min(b + 1));
    }
    if from >= end {
        return (StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, format!("bytes */{total}"))]).into_response();
    }
    let feed = Feed { copy, pos: from, end, file: None, phone: None };
    let body = futures_util::stream::unfold(Some(feed), |feed| async {
        let mut feed = feed.filter(|f| f.pos < f.end)?;
        match feed.next().await {
            Ok(bytes) => Some((Ok(bytes), Some(feed))),
            Err(e) => Some((Err(e), None)),
        }
    });
    let mut response = Response::new(Body::from_stream(body));
    let h = response.headers_mut();
    h.insert(header::ACCEPT_RANGES, header::HeaderValue::from_static("bytes"));
    h.insert(header::CONTENT_LENGTH, (end - from).into());
    if range.is_some() {
        if let Ok(v) = format!("bytes {from}-{}/{total}", end - 1).parse() {
            h.insert(header::CONTENT_RANGE, v);
        }
        *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
    response
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::process::Command as Run;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::sync::Arc;
    use std::time::Duration;

    use futures_util::{SinkExt, StreamExt};
    use lumen_core::{pairing::Pairing, Db, Engine, MediaKind};
    use tokio_tungstenite::{connect_async, tungstenite::Message};

    /// Celular de mentira, mais lento que o player. A primeira entrega do arquivo inteiro cai no meio.
    fn phone(file: PathBuf, rate: usize, sent: Arc<AtomicUsize>) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let whole = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let (file, sent, whole) = (file.clone(), sent.clone(), whole.clone());
                std::thread::spawn(move || {
                    let _ = serve(s, &file, rate, &sent, &whole);
                });
            }
        });
        port
    }

    fn serve(mut s: TcpStream, file: &Path, rate: usize, sent: &AtomicUsize, whole: &AtomicUsize) -> std::io::Result<()> {
        let mut from = None;
        for line in BufReader::new(s.try_clone()?).lines() {
            let line = line?.to_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(r) = line.strip_prefix("range: bytes=") {
                from = r.split('-').next().and_then(|n| n.parse::<u64>().ok());
            }
        }
        let mut f = std::fs::File::open(file)?;
        let size = f.metadata()?.len();
        let start = from.unwrap_or(0);
        f.seek(SeekFrom::Start(start))?;
        let status = if from.is_some() { "206 Partial Content" } else { "200 OK" };
        write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", size - start)?;
        let cut = from.is_none() && whole.fetch_add(1, Relaxed) == 0;
        let mut left = if cut { size / 2 } else { size - start };
        let mut buf = vec![0; rate / 20];
        while left > 0 {
            let n = f.read(&mut buf)?.min(left as usize);
            if n == 0 {
                break;
            }
            s.write_all(&buf[..n])?;
            sent.fetch_add(n, Relaxed);
            left -= n as u64;
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn plays_while_the_computer_keeps_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("celular.mp4.original");
        // MP4 como o do celular: o índice fica no fim.
        let made = Run::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30", "-t", "10"])
            .args(["-c:v", "libx264", "-preset", "ultrafast", "-b:v", "5M", "-minrate", "5M", "-maxrate", "5M", "-bufsize", "1M"])
            .args(["-x264-params", "nal-hrd=cbr", "-pix_fmt", "yuv420p", "-f", "mp4"])
            .arg(&original)
            .status()
            .is_ok_and(|s| s.success());
        if !made {
            return eprintln!("sem ffmpeg, pulando");
        }
        let size = std::fs::metadata(&original).unwrap().len();
        let sent = Arc::new(AtomicUsize::new(0));
        let port = phone(original.clone(), 2 * 1024 * 1024, sent.clone());
        let media = dir.path().join("media");
        std::fs::create_dir(&media).unwrap();

        let engine = Engine::new(Db::open_in_memory().unwrap());
        let mut cfg = crate::Config::new("Teste", 0);
        cfg.media_dir = Some(media.clone());
        let server = crate::start(engine.clone(), cfg).await.unwrap();
        let (mut ws, _) = connect_async(format!("ws://127.0.0.1:{}/ws", server.addr.port())).await.unwrap();
        let pin = Pairing::load(&engine.db()).unwrap().pin;
        ws.send(Message::Text(format!(r#"{{"type":"pair","pin":"{pin}","name":"Teste"}}"#).into())).await.unwrap();
        let show = format!(r#"{{"type":"show_remote","kind":"video","source":":{port}/v/abc/mp4","name":"Batismo","duration_ms":10000}}"#);
        ws.send(Message::Text(show.into())).await.unwrap();
        tokio::spawn(async move { while ws.next().await.is_some() {} });

        let started = std::time::Instant::now();
        let file = loop {
            if let Some(m) = engine.snapshot().live_media {
                break m.file;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "não entrou no ar");
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        let url = lumen_core::remote::path(&media, &file);
        assert!(url.starts_with("http://127.0.0.1:") && url.contains("/phone/"), "{url}");

        // O player (mesmo leitor do libmpv) toca do começo ao fim enquanto a cópia chega.
        let player = tokio::task::spawn_blocking(move || {
            Run::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-xerror", "-i", &url, "-f", "null", "-"]).output().unwrap()
        })
        .await
        .unwrap();
        assert!(player.status.success() && player.stderr.is_empty(), "{}", String::from_utf8_lossy(&player.stderr));

        let item = loop {
            if let Some(m) = engine.db().find_media(MediaKind::Video, "Batismo", size).unwrap() {
                break m;
            }
            assert!(started.elapsed() < Duration::from_secs(30), "a cópia não entrou na Mídia");
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        assert!(std::fs::read(media.join(&item.file)).unwrap() == std::fs::read(&original).unwrap(), "cópia diferente do original");
        assert_eq!(lumen_core::remote::loaded(&file), Some(1000));
        let total = sent.load(Relaxed) as u64;
        eprintln!("arquivo de {size} bytes, o celular mandou {total}");
        assert!(total < size * 3 / 2, "mandou coisa demais: {total} de {size}");
        drop(server);
    }
}
