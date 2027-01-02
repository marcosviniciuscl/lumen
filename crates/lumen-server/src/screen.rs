//! O telão em vídeo H.264 para o celular no modo tela (`GET /screen/video`). Quem desenha e comprime é
//! o programa ([`ScreenFn`]); aqui os quadros vão até o celular e o ritmo volta ([`Flow`]).
//!
//! O WebSocket fica sempre aberto. Os quadros vão por ele no cabo USB (e quando a rede não deixa
//! outro); no Wi-Fi vão por SRT ou WebRTC, a mesma escolha da câmera. O computador diz o caminho:
//! `{"path":"direct"}`, `{"path":"srt","port":..,"key":..}` ou `{"path":"webrtc"}`. O celular responde
//! [`Say`]: o último quadro que mostrou, se precisa de um inteiro, ou que o caminho não passou.

use std::io::Write;
use std::net::IpAddr;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use lumen_core::settings::CameraLink;
use lumen_core::stage::{self, OutputRole};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::{fail, rtc, AppState, Bye, Bytes, Presence, SrtOffer, NOT_PAIRED};

/// Sem ouvir nada do celular por este tempo (ele manda `ping` a cada 15 s): caiu.
const SILENCE: Duration = Duration::from_secs(40);
/// Começo de cada quadro por SRT, para o celular se achar depois de uma perda.
const MAGIC: &[u8; 4] = b"LMN1";

/// Um quadro comprimido (Annex B, com SPS e PPS antes dos inteiros).
#[derive(Clone, Debug)]
pub struct ScreenFrame {
    pub seq: u32,
    pub width: u16,
    pub height: u16,
    pub key: bool,
    pub data: Bytes,
}

impl ScreenFrame {
    /// Número, tamanho da imagem e se é inteiro; depois o H.264.
    fn packet(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(9 + self.data.len());
        b.extend(self.seq.to_be_bytes());
        b.extend(self.width.to_be_bytes());
        b.extend(self.height.to_be_bytes());
        b.push(self.key as u8);
        b.extend(&self.data[..]);
        b
    }

    /// O mesmo, com a marca e o tamanho: por SRT vai tudo emendado.
    fn framed(&self) -> Vec<u8> {
        let p = self.packet();
        let mut b = Vec::with_capacity(8 + p.len());
        b.extend(MAGIC);
        b.extend((p.len() as u32).to_be_bytes());
        b.extend(p);
        b
    }
}

/// O ritmo entre quem desenha e o celular: sem notícia dos últimos quadros, não adianta desenhar mais.
#[derive(Default)]
pub struct Flow {
    sent: AtomicU32,
    seen: AtomicU32,
    key: AtomicBool,
    hold: AtomicBool,
    weak: AtomicBool,
    cable: bool,
}

impl Flow {
    pub fn new(cable: bool) -> Self {
        Self { cable, ..Default::default() }
    }

    /// Está no cabo USB (não falta rede).
    pub fn cable(&self) -> bool {
        self.cable
    }

    /// O número do próximo quadro.
    pub fn next(&self) -> u32 {
        self.sent.fetch_add(1, Relaxed).wrapping_add(1)
    }

    /// Quadros mandados que o celular ainda não mostrou.
    pub fn waiting(&self) -> u32 {
        self.sent.load(Relaxed).wrapping_sub(self.seen.load(Relaxed))
    }

    /// O celular precisa de um quadro inteiro (acabou de ligar, ou perdeu algum).
    pub fn take_key(&self) -> bool {
        self.key.swap(false, Relaxed)
    }

    /// A ligação ainda não subiu: não desenha.
    pub fn held(&self) -> bool {
        self.hold.load(Relaxed)
    }

    /// A rede está perdendo pacotes (só o WebRTC conta assim; os outros, pelo [`Self::waiting`]).
    pub fn weak(&self) -> bool {
        self.weak.load(Relaxed)
    }

    pub(crate) fn set_weak(&self, weak: bool) {
        self.weak.store(weak, Relaxed);
    }

    /// O celular mostrou até o quadro `seq`.
    pub fn saw(&self, seq: u32) {
        // Só anda para a frente, e nunca além do que foi mandado.
        if seq.wrapping_sub(self.seen.load(Relaxed)) <= self.waiting() {
            self.seen.store(seq, Relaxed);
        }
    }

    /// Começa de novo com um quadro inteiro.
    pub fn restart(&self) {
        self.seen.store(self.sent.load(Relaxed), Relaxed);
        self.hold.store(false, Relaxed);
        self.key.store(true, Relaxed);
    }

    /// Espera a ligação subir ([`Self::restart`]).
    pub fn wait_link(&self) {
        self.hold.store(true, Relaxed);
        self.weak.store(false, Relaxed);
    }
}

/// Uma tela de celular sendo desenhada. Largá-la encerra.
pub struct ScreenVideo {
    pub frames: mpsc::Receiver<ScreenFrame>,
    pub flow: Arc<Flow>,
}

/// Começa a desenhar a tela `id` (`true`: pelo cabo). `Err`: não dá, e o celular usa a página.
pub type ScreenFn = Arc<dyn Fn(&str, bool) -> Result<ScreenVideo, String> + Send + Sync>;

/// Por onde o vídeo está indo e a altura da imagem, para "Telas e saídas".
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScreenLink {
    /// `cable`, `srt`, `webrtc` ou `direct`.
    pub path: &'static str,
    pub height: u16,
}

#[derive(Deserialize)]
pub(crate) struct ScreenQuery {
    id: String,
    token: Option<String>,
}

/// O que o celular diz.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Say {
    /// O último quadro que entrou no player.
    seen: Option<u32>,
    /// Quer um quadro inteiro.
    key: bool,
    /// O SRT ou o WebRTC não passou nesta rede: manda por aqui.
    direct: bool,
    webrtc: Option<Offer>,
    /// A imagem não apareceu, e por quê: vai para o registro.
    problem: Option<String>,
}

#[derive(Deserialize)]
struct Offer {
    offer: String,
    /// O endereço em que o celular acha este computador.
    host: IpAddr,
}

pub(crate) async fn by_wifi(ws: WebSocketUpgrade, q: Query<ScreenQuery>, st: State<AppState>) -> Response {
    open(ws, q.0, st.0, false)
}

pub(crate) async fn by_cable(ws: WebSocketUpgrade, q: Query<ScreenQuery>, st: State<AppState>) -> Response {
    open(ws, q.0, st.0, true)
}

fn open(ws: WebSocketUpgrade, q: ScreenQuery, st: AppState, cable: bool) -> Response {
    if !st.authorized(q.token.as_deref()) {
        return fail(StatusCode::UNAUTHORIZED, NOT_PAIRED);
    }
    if !allowed(&st, &q) {
        return fail(StatusCode::FORBIDDEN, "esta tela não é em vídeo");
    }
    let Some(start) = &st.screen_video else {
        return fail(StatusCode::NOT_FOUND, "sem vídeo para telas");
    };
    match start(&q.id, cable) {
        Ok(video) => ws.on_upgrade(move |socket| serve(socket, st, q, video)),
        Err(why) => {
            tracing::debug!(target: "lumen::telao", "tela “{}” sem vídeo: {why}", q.id);
            fail(StatusCode::CONFLICT, why)
        }
    }
}

/// O aparelho pode usar esta tela, e ela é uma apresentação pela rede.
fn allowed(st: &AppState, q: &ScreenQuery) -> bool {
    st.who(q.token.as_deref(), &st.general()).0.can_ask()
        && stage::load_outputs(&st.engine.db())
            .is_ok_and(|l| l.iter().any(|o| o.id == q.id && o.network && o.role == OutputRole::Presentation))
}

enum Path {
    Direct,
    Srt(Relay),
    /// `None`: esperando a oferta do celular.
    Webrtc(Option<rtc::Show>),
}

/// Escolhe o caminho e diz ao celular.
fn choose(st: &AppState, flow: &Flow, no_udp: bool) -> (Path, serde_json::Value) {
    if !flow.cable() && !no_udp {
        match st.general().remote.camera_link {
            CameraLink::Srt => {
                if let Some((relay, o)) = Relay::open() {
                    flow.wait_link();
                    return (Path::Srt(relay), serde_json::json!({ "path": "srt", "port": o.port, "key": o.key }));
                }
            }
            CameraLink::Webrtc => {
                flow.wait_link();
                return (Path::Webrtc(None), serde_json::json!({ "path": "webrtc" }));
            }
        }
    }
    flow.set_weak(false);
    flow.restart();
    (Path::Direct, serde_json::json!({ "path": "direct" }))
}

async fn serve(mut socket: WebSocket, st: AppState, q: ScreenQuery, mut video: ScreenVideo) {
    let _presence = Presence::new(st.screens.clone(), Some(q.id.clone()));
    let bye = Bye { screen: Some(q.id.clone()), who: None, on_event: st.on_event.clone() };
    bye.hello();
    let flow = video.flow.clone();
    let _link = LinkInfo(st.clone(), q.id.clone());
    let mut no_udp = false;
    let mut link = st.general().remote.camera_link;
    let (mut path, hello) = choose(&st, &flow, no_udp);
    let mut reply = Some(hello);
    let mut height = 0;
    let mut heard = Instant::now();
    let mut settings = st.settings.clone();
    let mut check = tokio::time::interval(Duration::from_secs(5));
    loop {
        if let Some(r) = reply.take() {
            if socket.send(Message::Text(r.to_string().into())).await.is_err() {
                break;
            }
            height = 0;
        }
        tokio::select! {
            frame = video.frames.recv() => {
                let Some(frame) = frame else { break };
                if frame.height != height {
                    height = frame.height;
                    _link.set(ScreenLink { path: match &path {
                        Path::Direct if flow.cable() => "cable",
                        Path::Direct => "direct",
                        Path::Srt(_) => "srt",
                        Path::Webrtc(_) => "webrtc",
                    }, height });
                }
                match &mut path {
                    Path::Direct => if socket.send(Message::Binary(frame.packet().into())).await.is_err() { break },
                    Path::Srt(r) => r.send(&frame),
                    Path::Webrtc(Some(l)) => l.send(frame),
                    Path::Webrtc(None) => {}
                }
            }
            msg = socket.recv() => {
                heard = Instant::now();
                let text = match msg {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => continue,
                };
                let Ok(say) = serde_json::from_str::<Say>(&text) else { continue };
                if let Some(seq) = say.seen {
                    flow.saw(seq);
                }
                if say.key {
                    flow.restart();
                }
                if let Some(why) = say.problem {
                    let why: String = why.chars().filter(|c| !c.is_control()).take(300).collect();
                    tracing::warn!("tela “{}”: o celular não mostrou a imagem: {why}", q.id);
                }
                if say.direct && !matches!(path, Path::Direct) {
                    tracing::debug!(target: "lumen::telao", "tela “{}”: a rede não deixou o UDP, vai pelo WebSocket", q.id);
                    no_udp = true;
                    let (p, r) = choose(&st, &flow, no_udp);
                    (path, reply) = (p, Some(r));
                }
                if let (Some(o), Path::Webrtc(l)) = (say.webrtc, &mut path) {
                    flow.wait_link();
                    let (show, answer) = rtc::show(&o.offer, o.host, flow.clone()).unzip();
                    *l = show;
                    reply = Some(serde_json::json!({ "answer": answer }));
                }
            }
            _ = async { tokio::select! { _ = check.tick() => {}, Ok(()) = settings.changed() => {} } } => {
                // Removido no computador, a tela mudou de função ou o celular sumiu.
                if heard.elapsed() > SILENCE || !st.authorized(q.token.as_deref()) || !allowed(&st, &q) {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
                let now = st.general().remote.camera_link;
                if now != link && !flow.cable() {
                    (link, no_udp) = (now, false);
                    let (p, r) = choose(&st, &flow, no_udp);
                    (path, reply) = (p, Some(r));
                }
            }
        }
    }
}

/// Tira o caminho da lista quando a conexão acaba.
struct LinkInfo(AppState, String);

impl LinkInfo {
    fn set(&self, link: ScreenLink) {
        if let Ok(mut m) = self.0.screen_links.lock() {
            m.insert(self.1.clone(), link);
        }
    }
}

impl Drop for LinkInfo {
    fn drop(&mut self) {
        if let Ok(mut m) = self.0.screen_links.lock() {
            m.remove(&self.1);
        }
    }
}

/// Manda os quadros por SRT. O ffmpeg do pacote só repassa: não comprime de novo.
struct Relay {
    child: Child,
    tx: SyncSender<Vec<u8>>,
}

impl Relay {
    fn open() -> Option<(Self, SrtOffer)> {
        // Uma porta livre; o ffmpeg a abre em seguida.
        let port = std::net::UdpSocket::bind("0.0.0.0:0").ok()?.local_addr().ok()?.port();
        let offer = SrtOffer { port, key: lumen_core::pairing::new_secret() };
        let to = format!("srt://0.0.0.0:{port}?mode=listener&latency=120000&pkt_size=1316&passphrase={}", offer.key);
        let mut child = lumen_core::tools::command("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-probesize", "32", "-f", "data", "-i", "pipe:0", "-map", "0", "-c", "copy"])
            .args(["-flush_packets", "1", "-f", "data", &to])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut input = child.stdin.take()?;
        let (tx, rx) = sync_channel::<Vec<u8>>(30);
        std::thread::Builder::new()
            .name("tela-srt".into())
            .spawn(move || rx.into_iter().take_while(|b| input.write_all(b).is_ok()).for_each(drop))
            .ok()?;
        Some((Self { child, tx }, offer))
    }

    /// Fila cheia: larga o quadro. O celular vê o buraco nos números e pede um inteiro.
    fn send(&self, frame: &ScreenFrame) {
        let _ = self.tx.try_send(frame.framed());
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn flow_counts_what_the_phone_did_not_show() {
        let f = Flow::new(false);
        for _ in 0..5 {
            f.next();
        }
        f.saw(3);
        assert_eq!(f.waiting(), 2);
        f.saw(1); // aviso atrasado
        f.saw(99); // de outra conexão
        assert_eq!(f.waiting(), 2);
        f.restart();
        assert_eq!((f.waiting(), f.take_key(), f.take_key()), (0, true, false));
    }

    /// Os quadros saem do outro lado iguais e na hora, com a entrada ainda aberta.
    #[test]
    fn srt_carries_the_frames() {
        if !lumen_core::tools::command("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success()) {
            return;
        }
        let (relay, offer) = Relay::open().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let from = format!("srt://127.0.0.1:{}?mode=caller&latency=120000&passphrase={}", offer.port, offer.key);
        let mut phone = lumen_core::tools::command("ffmpeg")
            .args(["-loglevel", "error", "-probesize", "32", "-f", "data", "-i", &from, "-map", "0", "-c", "copy", "-flush_packets", "1", "-f", "data", "pipe:1"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(700));
        let frames: Vec<ScreenFrame> = (1..=3u32)
            .map(|seq| ScreenFrame { seq, width: 1280, height: 720, key: seq == 1, data: vec![seq as u8; 9000 * seq as usize].into() })
            .collect();
        frames.iter().for_each(|f| relay.send(f));
        let want: Vec<u8> = frames.iter().flat_map(|f| f.framed()).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let (mut out, n) = (phone.stdout.take().unwrap(), want.len());
        std::thread::spawn(move || {
            let mut got = vec![0; n];
            let _ = tx.send(out.read_exact(&mut got).map(|_| got));
        });
        let got = rx.recv_timeout(Duration::from_secs(8));
        let _ = phone.kill();
        let _ = phone.wait();
        assert!(got.expect("nada chegou").unwrap() == want);
    }

    /// O celular pareado recebe os quadros, conta o que mostrou e troca de caminho; os outros, não.
    #[tokio::test(flavor = "multi_thread")]
    async fn phone_gets_the_screen_in_video() {
        use futures_util::{SinkExt, StreamExt};
        use lumen_core::stage::OutputConfig;
        use lumen_core::{Db, Engine, GeneralSettings, Pairing};
        use tokio_tungstenite::{connect_async, tungstenite::Message as TMsg};
        let engine = Engine::new(Db::open_in_memory().unwrap());
        let token = {
            let db = engine.db();
            let out = |id: &str, role| OutputConfig { id: id.into(), network: true, role, ..Default::default() };
            stage::save_outputs(&db, &[out("cel-a", OutputRole::Presentation), out("cel-b", OutputRole::Preacher)]).unwrap();
            let mut p = Pairing::load(&db).unwrap();
            p.require = true;
            let pin = p.pin.clone();
            let t = p.pair(&pin, "Celular", 1).unwrap();
            p.save(&db).unwrap();
            t
        };
        let (opened, mut source) = mpsc::unbounded_channel();
        let start: ScreenFn = Arc::new(move |id, cable| {
            assert_eq!((id, cable), ("cel-a", false));
            let (tx, frames) = mpsc::channel(8);
            let flow = Arc::new(Flow::new(cable));
            opened.send((tx, flow.clone())).unwrap();
            Ok(ScreenVideo { frames, flow })
        });
        let server = crate::start(engine.clone(), crate::Config { screen_video: Some(start), ..crate::Config::new("T", 0) }).await.unwrap();
        let url = |id: &str, t: &str| format!("ws://127.0.0.1:{}/screen/video?id={id}&token={t}", server.addr.port());
        assert!(connect_async(url("cel-a", "errado")).await.is_err());
        assert!(connect_async(url("cel-b", &token)).await.is_err(), "retorno não é em vídeo");
        let (mut phone, _) = connect_async(url("cel-a", &token)).await.unwrap();
        let (tx, flow) = source.recv().await.unwrap();
        let text = |m: TMsg| serde_json::from_str::<serde_json::Value>(m.to_text().unwrap()).unwrap();
        // Por SRT primeiro: não desenha até ligar. A rede não deixou: segue por aqui.
        assert_eq!(text(phone.next().await.unwrap().unwrap())["path"], "srt");
        assert!(flow.held());
        phone.send(TMsg::Text(r#"{"direct":true}"#.into())).await.unwrap();
        assert_eq!(text(phone.next().await.unwrap().unwrap())["path"], "direct");
        assert!(!flow.held() && flow.take_key());
        tx.send(ScreenFrame { seq: flow.next(), width: 1280, height: 720, key: true, data: Bytes::from_static(b"abc") }).await.unwrap();
        let got = phone.next().await.unwrap().unwrap().into_data();
        assert_eq!(&got[..], b"\0\0\0\x01\x05\x00\x02\xd0\x01abc");
        assert_eq!(server.screen_links()["cel-a"], ScreenLink { path: "direct", height: 720 });
        assert_eq!((flow.waiting(), server.connected()["cel-a"]), (1, 1));
        phone.send(TMsg::Text(r#"{"seen":1}"#.into())).await.unwrap();
        while flow.waiting() > 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // Trocou a transmissão no computador: o celular muda na hora.
        {
            let db = engine.db();
            let mut g = GeneralSettings::load(&db).unwrap();
            g.remote.camera_link = CameraLink::Webrtc;
            g.save(&db).unwrap();
        }
        server.settings_changed();
        assert_eq!(text(phone.next().await.unwrap().unwrap())["path"], "webrtc");
        // Removido de Telas e saídas: a conexão acaba.
        stage::save_outputs(&engine.db(), &[]).unwrap();
        server.settings_changed();
        assert!(!matches!(phone.next().await, Some(Ok(TMsg::Binary(_) | TMsg::Text(_)))));
        tx.closed().await;
        assert!(server.screen_links().is_empty());
    }
}
