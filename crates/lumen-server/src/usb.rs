//! Câmera do celular e o celular como tela pelo cabo USB (pedido do usuário, sem ancoragem). O `adb reverse` faz a porta
//! [`PHONE_PORT`] do celular cair numa porta deste computador que **só** serve os dois: o resto do
//! servidor confia em quem chega por `127.0.0.1`, e o celular chega assim pelo cabo.
//!
//! O celular precisa ter a "Depuração USB" ligada e ter aceitado este computador.

use std::ffi::OsString;
use std::net::SocketAddr;
use std::process::Command;
use std::time::Duration;

use axum::routing::get;
use axum::Router;

use crate::{camera_publish, info, screen, AppState};

/// Porta que o app procura no próprio celular (`UsbLink` no Android).
pub const PHONE_PORT: u16 = 47811;

pub(crate) async fn start(st: AppState, adb: OsString) -> std::io::Result<(SocketAddr, [tokio::task::JoinHandle<()>; 2])> {
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let addr = listener.local_addr()?;
    let app = Router::new().route("/info", get(info)).route("/camera/publish", get(camera_publish)).route("/screen/video", get(screen::by_cable)).with_state(st);
    let serve = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("porta do cabo USB parou: {e}");
        }
    });
    let watch = tokio::spawn(async move {
        let mut linked: Vec<String> = vec![];
        loop {
            let (program, before) = (adb.clone(), linked.clone());
            let Ok(now) = tokio::task::spawn_blocking(move || link(&program, &before, addr.port())).await else { break };
            let wait = now.is_some();
            linked = now.unwrap_or_default();
            // Sem adb neste computador: olha de novo de vez em quando.
            tokio::time::sleep(Duration::from_secs(if wait { 3 } else { 60 })).await;
        }
    });
    Ok((addr, [serve, watch]))
}

/// Liga o cabo dos celulares novos. Devolve os que estão ligados; `None` sem `adb`.
fn link(adb: &OsString, linked: &[String], port: u16) -> Option<Vec<String>> {
    let run = |args: &[&str]| {
        let mut c = Command::new(adb);
        c.args(args);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        c.output()
    };
    let list = run(&["devices"]).ok()?;
    let mut now = vec![];
    for serial in ready(&String::from_utf8_lossy(&list.stdout)) {
        if linked.contains(&serial) {
            now.push(serial);
            continue;
        }
        let (from, to) = (format!("tcp:{PHONE_PORT}"), format!("tcp:{port}"));
        match run(&["-s", &serial, "reverse", &from, &to]) {
            Ok(o) if o.status.success() => {
                tracing::debug!(target: "lumen::camera", "cabo USB ligado: {serial}");
                now.push(serial);
            }
            failed => tracing::debug!(target: "lumen::camera", "cabo USB de {serial} não ligou: {failed:?}"),
        }
    }
    Some(now)
}

/// Os aparelhos prontos na saída do `adb devices` (os não autorizados ficam de fora).
fn ready(devices: &str) -> Vec<String> {
    devices
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(_, state)| state.trim() == "device")
        .map(|(serial, _)| serial.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_authorized_phones() {
        assert_eq!(ready("List of devices attached\nABC\tdevice\nXYZ\tunauthorized\nQ\toffline\n\n"), ["ABC"]);
    }

    /// Com um `adb` de mentira: liga o cabo, e a porta dele só serve a câmera e a tela.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn cable_reaches_only_the_camera() {
        use std::os::unix::fs::PermissionsExt;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = tempfile::tempdir().unwrap();
        let (adb, log) = (dir.path().join("adb"), dir.path().join("log"));
        let script = format!("#!/bin/sh\necho \"$@\" >> {}\n[ \"$1\" = devices ] && printf 'List of devices attached\\nABC\\tdevice\\n'\nexit 0\n", log.display());
        std::fs::write(&adb, script).unwrap();
        std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).unwrap();
        let engine = lumen_core::Engine::new(lumen_core::Db::open_in_memory().unwrap());
        let mut cfg = crate::Config::new("Teste", 0);
        cfg.adb = Some(adb.into());
        let server = crate::start(engine, cfg).await.unwrap();
        let addr = server.usb_addr.unwrap();
        let want = format!("-s ABC reverse tcp:{PHONE_PORT} tcp:{}", addr.port());
        let started = std::time::Instant::now();
        while !std::fs::read_to_string(&log).is_ok_and(|l| l.contains(&want)) {
            assert!(started.elapsed() < Duration::from_secs(5), "não ligou o cabo");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let status = |path: &'static str| async move {
            let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
            s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
            let mut got = String::new();
            s.read_to_string(&mut got).await.unwrap();
            got.split_whitespace().nth(1).unwrap().to_string()
        };
        assert_eq!(status("/info").await, "200");
        // Sem ser um WebSocket é recusado, mas existe.
        assert_ne!(status("/screen/video?id=x").await, "404");
        for closed in ["/ws", "/screen/watch?id=main", "/phone/abc", "/upload", "/", "/media/a.mp4"] {
            assert_eq!(status(closed).await, "404", "{closed}");
        }
    }
}
