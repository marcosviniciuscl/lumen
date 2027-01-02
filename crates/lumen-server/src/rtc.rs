//! Câmera do celular por WebRTC (biblioteca str0m), a outra escolha além do SRT. O computador
//! responde à oferta do app, junta os quadros e os entrega ao mesmo decodificador. No sentido
//! contrário ([`show`]), manda o telão ao celular no modo tela. A ligação é direta na rede local (sem servidor de fora), cifrada pelo próprio WebRTC.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use str0m::change::SdpOffer;
use str0m::format::Codec;
use str0m::media::{KeyframeRequestKind, MediaTime, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc};
use tokio::sync::mpsc;

use crate::{Bytes, Flow, ScreenFrame, VideoCodec};

/// Só há quadro inteiro quando se pede: sem isto, quem perdeu um não se recupera.
const KEYFRAME_EVERY: Duration = Duration::from_secs(2);

/// A ligação aberta. Largá-la encerra.
pub(crate) struct Link {
    stop: Arc<AtomicBool>,
    pub(crate) frames: mpsc::Receiver<(VideoCodec, Bytes)>,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

fn answer(offer: &str, ip: IpAddr, vp8: bool) -> Option<(Rtc, UdpSocket, SocketAddr, String)> {
    let offer = SdpOffer::from_sdp_string(offer).ok()?;
    let socket = UdpSocket::bind((IpAddr::from(std::net::Ipv4Addr::UNSPECIFIED), 0)).ok()?;
    let local = SocketAddr::new(ip, socket.local_addr().ok()?.port());
    let mut rtc = Rtc::builder()
        .clear_codecs()
        .enable_h264(true)
        .enable_vp8(vp8)
        .set_ice_lite(true)
        .set_stats_interval(Some(Duration::from_secs(1)))
        .build(Instant::now());
    rtc.add_local_candidate(Candidate::host(local, "udp").ok()?)?;
    let answer = rtc.sdp_api().accept_offer(offer).ok()?.to_sdp_string();
    Some((rtc, socket, local, answer))
}

/// O telão indo para um celular. Largá-lo encerra.
pub(crate) struct Show {
    stop: Arc<AtomicBool>,
    tx: SyncSender<ScreenFrame>,
    flow: Arc<Flow>,
}

impl Show {
    /// Fila cheia: larga o quadro e começa de novo com um inteiro.
    pub(crate) fn send(&self, frame: ScreenFrame) {
        match self.tx.try_send(frame) {
            Err(TrySendError::Full(_)) => self.flow.restart(),
            // A ligação caiu: o celular pede outra.
            Err(TrySendError::Disconnected(_)) => self.flow.wait_link(),
            Ok(()) => {}
        }
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

/// Responde à oferta de um celular que só vai assistir ao telão. Desenhar só começa quando a ligação sobe.
pub(crate) fn show(offer: &str, ip: IpAddr, flow: Arc<Flow>) -> Option<(Show, String)> {
    let (rtc, socket, local, answer) = answer(offer, ip, false)?;
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = sync_channel(15);
    let (stopped, pace) = (stop.clone(), flow.clone());
    std::thread::Builder::new().name("tela-webrtc".into()).spawn(move || run_show(rtc, socket, local, rx, pace, stopped)).ok()?;
    Some((Show { stop, tx, flow }, answer))
}

fn run_show(mut rtc: Rtc, socket: UdpSocket, local: SocketAddr, rx: Receiver<ScreenFrame>, flow: Arc<Flow>, stop: Arc<AtomicBool>) {
    let mut buf = vec![0; 2000];
    let mut video: Option<Mid> = None;
    let start = Instant::now();
    let mut asked: Option<Instant> = None;
    while !stop.load(Relaxed) && rtc.is_alive() {
        let timeout = match rtc.poll_output() {
            Ok(Output::Timeout(t)) => t,
            Ok(Output::Transmit(t)) => {
                let _ = socket.send_to(&t.contents, t.destination);
                continue;
            }
            Ok(Output::Event(e)) => {
                match e {
                    Event::IceConnectionStateChange(IceConnectionState::Disconnected) => break,
                    Event::Connected => flow.restart(),
                    Event::MediaAdded(m) => video = Some(m.mid),
                    // O compressor recomeça a cada pedido: no máximo um por segundo.
                    Event::KeyframeRequest(_) if asked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) => {
                        asked = Some(Instant::now());
                        flow.restart();
                    }
                    Event::MediaEgressStats(s) => {
                        flow.set_weak(s.loss.is_some_and(|l| l > 0.05) || s.rtt.is_some_and(|t| t > Duration::from_millis(400)))
                    }
                    _ => {}
                }
                continue;
            }
            Err(e) => {
                tracing::debug!(target: "lumen::telao", "WebRTC: {e}");
                break;
            }
        };
        if let Ok(f) = rx.try_recv() {
            if let Some(w) = video.and_then(|mid| rtc.writer(mid)) {
                let pt = w.payload_params().find(|p| p.spec().codec == Codec::H264).map(|p| p.pt());
                if let Some(pt) = pt {
                    let now = Instant::now();
                    let time = MediaTime::from_90khz((now - start).as_micros() as u64 * 9 / 100);
                    let _ = w.write(pt, now, time, f.data.to_vec());
                }
            }
            flow.saw(f.seq);
            continue;
        }
        // Espera curta: um quadro novo não fica parado aqui.
        let wait = timeout.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), Duration::from_millis(4));
        let _ = socket.set_read_timeout(Some(wait));
        let input = match socket.recv_from(&mut buf) {
            Ok((n, source)) => match (&buf[..n]).try_into() {
                Ok(contents) => Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents }),
                Err(_) => continue,
            },
            Err(_) => Input::Timeout(Instant::now()),
        };
        if rtc.handle_input(input).is_err() {
            break;
        }
    }
}

/// Responde à oferta do celular, que alcança este computador no endereço `ip`.
pub(crate) fn accept(offer: &str, ip: IpAddr) -> Option<(Link, String)> {
    let (rtc, socket, local, answer) = answer(offer, ip, true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, frames) = mpsc::channel(15);
    let stopped = stop.clone();
    std::thread::Builder::new().name("camera-webrtc".into()).spawn(move || run(rtc, socket, local, tx, stopped)).ok()?;
    Some((Link { stop, frames }, answer))
}

fn run(mut rtc: Rtc, socket: UdpSocket, local: SocketAddr, tx: mpsc::Sender<(VideoCodec, Bytes)>, stop: Arc<AtomicBool>) {
    let mut buf = vec![0; 2000];
    let mut video: Option<Mid> = None;
    let mut asked = Instant::now();
    let mut lost = false;
    while !stop.load(Relaxed) && rtc.is_alive() {
        let timeout = match rtc.poll_output() {
            Ok(Output::Timeout(t)) => t,
            Ok(Output::Transmit(t)) => {
                let _ = socket.send_to(&t.contents, t.destination);
                continue;
            }
            Ok(Output::Event(Event::IceConnectionStateChange(IceConnectionState::Disconnected))) => break,
            Ok(Output::Event(Event::MediaAdded(m))) => {
                video = Some(m.mid);
                continue;
            }
            Ok(Output::Event(Event::MediaData(d))) => {
                let codec = match d.params.spec().codec {
                    Codec::H264 => VideoCodec::H264,
                    Codec::Vp8 => VideoCodec::Vp8,
                    _ => continue,
                };
                lost |= !d.contiguous;
                // Fila cheia: larga o quadro; o próximo pedido de quadro inteiro arruma a imagem.
                lost |= tx.try_send((codec, Bytes::copy_from_slice(&d.data))).is_err();
                if tx.is_closed() {
                    break;
                }
                continue;
            }
            Ok(Output::Event(_)) => continue,
            Err(e) => {
                tracing::debug!(target: "lumen::camera", "WebRTC: {e}");
                break;
            }
        };
        let wait = if lost { Duration::from_millis(500) } else { KEYFRAME_EVERY };
        if let (Some(mid), true) = (video, asked.elapsed() >= wait) {
            asked = Instant::now();
            lost = false;
            if let Some(mut w) = rtc.writer(mid) {
                let _ = w.request_keyframe(None, KeyframeRequestKind::Pli);
            }
            // O pedido é uma mudança: esvazia a saída antes de esperar a rede.
            continue;
        }
        // Espera curta: é o que deixa perceber logo que a ligação foi largada.
        let wait = timeout.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), Duration::from_millis(100));
        let _ = socket.set_read_timeout(Some(wait));
        let input = match socket.recv_from(&mut buf) {
            Ok((n, source)) => match (&buf[..n]).try_into() {
                Ok(contents) => Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: local, contents }),
                Err(_) => continue,
            },
            Err(_) => Input::Timeout(Instant::now()),
        };
        if rtc.handle_input(input).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use str0m::media::{Direction, MediaKind, MediaTime};

    /// Um "celular" (o próprio str0m, oferecendo) manda quadros H.264 e eles chegam iguais.
    #[test]
    fn frames_from_the_phone_arrive_whole() {
        let phone_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let phone_addr = phone_socket.local_addr().unwrap();
        let mut phone = Rtc::builder().clear_codecs().enable_h264(true).build(Instant::now());
        phone.add_local_candidate(Candidate::host(phone_addr, "udp").unwrap()).unwrap();
        let mut change = phone.sdp_api();
        let mid = change.add_media(MediaKind::Video, Direction::SendOnly, None, None, None);
        let (offer, pending) = change.apply().unwrap();
        let (mut link, answer) = accept(&offer.to_sdp_string(), "127.0.0.1".parse().unwrap()).unwrap();
        phone.sdp_api().accept_answer(pending, str0m::change::SdpAnswer::from_sdp_string(&answer).unwrap()).unwrap();
        // Um quadro inteiro grande o bastante para ir em vários pacotes.
        let mut idr = vec![0, 0, 0, 1, 0x65];
        idr.extend((0..5000).map(|i| (i % 200) as u8 + 20));
        let mut frame = vec![0, 0, 0, 1, 0x67, 0x42, 0xC0, 0x1F, 0, 0, 0, 1, 0x68, 0xCE, 0x3C, 0x80];
        frame.extend(&idr);
        let (start, mut connected, mut sent) = (Instant::now(), false, Instant::now());
        let mut buf = vec![0; 2000];
        loop {
            assert!(start.elapsed() < Duration::from_secs(10), "nada chegou (conectado: {connected})");
            if let Ok((codec, got)) = link.frames.try_recv() {
                assert_eq!(codec, VideoCodec::H264);
                assert!(got.windows(idr.len() - 4).any(|w| w == &idr[4..]), "{} bytes", got.len());
                break;
            }
            let timeout = loop {
                match phone.poll_output().unwrap() {
                    Output::Timeout(t) => break t,
                    Output::Transmit(t) => drop(phone_socket.send_to(&t.contents, t.destination)),
                    Output::Event(Event::Connected) => connected = true,
                    Output::Event(_) => {}
                }
            };
            if connected && sent.elapsed() > Duration::from_millis(100) {
                sent = Instant::now();
                let w = phone.writer(mid).unwrap();
                let pt = w.payload_params().next().unwrap().pt();
                let time = MediaTime::from_90khz(start.elapsed().as_millis() as u64 * 90);
                w.write(pt, Instant::now(), time, frame.clone()).unwrap();
                continue;
            }
            let wait = timeout.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), Duration::from_millis(20));
            phone_socket.set_read_timeout(Some(wait)).unwrap();
            let input = match phone_socket.recv_from(&mut buf) {
                Ok((n, source)) => {
                    Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: phone_addr, contents: (&buf[..n]).try_into().unwrap() })
                }
                Err(_) => Input::Timeout(Instant::now()),
            };
            phone.handle_input(input).unwrap();
        }
    }

    /// No sentido contrário: o "celular" só assiste, e o quadro do telão chega inteiro.
    #[test]
    fn the_screen_arrives_whole_on_the_phone() {
        let phone_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let phone_addr = phone_socket.local_addr().unwrap();
        let mut phone = Rtc::builder().clear_codecs().enable_h264(true).build(Instant::now());
        phone.add_local_candidate(Candidate::host(phone_addr, "udp").unwrap()).unwrap();
        let mut change = phone.sdp_api();
        change.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
        let (offer, pending) = change.apply().unwrap();
        let flow = Arc::new(Flow::new(false));
        flow.wait_link();
        let (show, answer) = show(&offer.to_sdp_string(), "127.0.0.1".parse().unwrap(), flow.clone()).unwrap();
        phone.sdp_api().accept_answer(pending, str0m::change::SdpAnswer::from_sdp_string(&answer).unwrap()).unwrap();
        let mut idr = vec![0x65];
        idr.extend((0..50_000).map(|i| (i % 200) as u8 + 20));
        let mut data = vec![0, 0, 0, 1, 0x67, 0x42, 0xC0, 0x1F, 0, 0, 0, 1, 0x68, 0xCE, 0x3C, 0x80, 0, 0, 0, 1];
        data.extend(&idr);
        let (start, mut sent) = (Instant::now(), Instant::now());
        let mut buf = vec![0; 2000];
        'all: loop {
            assert!(start.elapsed() < Duration::from_secs(10), "nada chegou (ligou: {})", !flow.held());
            if !flow.held() && sent.elapsed() > Duration::from_millis(200) {
                sent = Instant::now();
                show.send(ScreenFrame { seq: flow.next(), width: 1280, height: 720, key: true, data: data.clone().into() });
            }
            let timeout = loop {
                match phone.poll_output().unwrap() {
                    Output::Timeout(t) => break t,
                    Output::Transmit(t) => drop(phone_socket.send_to(&t.contents, t.destination)),
                    Output::Event(Event::MediaData(d)) => {
                        assert!(d.data.windows(idr.len()).any(|w| w == idr), "{} bytes", d.data.len());
                        break 'all;
                    }
                    Output::Event(_) => {}
                }
            };
            let wait = timeout.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(1), Duration::from_millis(5));
            phone_socket.set_read_timeout(Some(wait)).unwrap();
            let input = match phone_socket.recv_from(&mut buf) {
                Ok((n, source)) => {
                    Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: phone_addr, contents: (&buf[..n]).try_into().unwrap() })
                }
                Err(_) => Input::Timeout(Instant::now()),
            };
            phone.handle_input(input).unwrap();
        }
        assert_eq!(flow.waiting(), 0);
    }
}
