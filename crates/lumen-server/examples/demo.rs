//! Servidor de teste das telas pela rede, sem o app desktop.
//!
//!     cd apps/desktop && npm run build && cd ../..
//!     cargo run -p lumen-server --example demo -- 7071
//!
//! Abra http://localhost:7071 no navegador. Um comando por linha no terminal:
//! `n` (próximo slide), `p` (anterior), `b` (tela preta),
//! `c` (primeira câmera de celular no ar), `h` (tira a câmera),
//! `s <cena>` (projection, camera, camera_caption, caption, side_by_side, pip).
//! Já cria a saída "Transmissão" (`#/output/obs`), que segue as cenas.
//! Imprime um token de aparelho pareado, para testar envio de arquivos e câmera.
use lumen_core::{stage, Command, Db, Engine, OutputConfig, OutputMode, Pairing, Song};
use lumen_server::{Asset, AssetFn, Config};
use std::{path::PathBuf, sync::Arc};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let port = std::env::args().nth(1).and_then(|p| p.parse().ok()).unwrap_or(7071);
    let mut db = Db::open_in_memory()?;
    lumen_core::builtin::install_missing(&mut db)?;
    let id = db.save_song(&Song {
        title: "Teste".into(),
        lyrics: "Primeiro slide\npela rede\n\nSegundo slide\n\nTerceiro slide".into(),
        ..Default::default()
    })?;
    stage::save_outputs(
        &db,
        &[
            OutputConfig { scenes: true, ..Default::default() },
            OutputConfig { id: "obs".into(), name: "Transmissão".into(), network: true, scenes: true, ..Default::default() },
        ],
    )?;
    let engine = Engine::new(db);
    engine.apply(Command::AddSong { song_id: id, adhoc: false })?;
    let item = engine.snapshot().service.items[0].id;
    engine.apply(Command::GoLive { item, slide: 0 })?;
    // Automações do relógio (a contagem que zerou sai sozinha), como no programa.
    let ticker = engine.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(lumen_core::engine::TICK_MS)).await;
            ticker.tick(lumen_core::engine::now_ms());
        }
    });

    let dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/dist");
    let assets: AssetFn = Arc::new(move |p: &str| {
        let bytes = std::fs::read(dist.join(p)).ok()?;
        let mime = match p.rsplit('.').next() {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "text/javascript",
            Some("css") => "text/css",
            Some("svg") => "image/svg+xml",
            Some("png") => "image/png",
            _ => "application/octet-stream",
        };
        Some(Asset { bytes, mime: mime.into() })
    });
    let (token, pin) = {
        let db = engine.db();
        let mut p = Pairing::load(&db)?;
        let pin = p.pin.clone();
        let t = p.pair(&pin, "Demo", 0).expect("pin");
        p.save(&db)?;
        (t, pin)
    };
    let media = std::env::temp_dir().join("lumen-demo-media");
    std::fs::create_dir_all(&media)?;
    let cfg = Config {
        assets: Some(assets),
        media_dir: Some(media.clone()),
        // APK posto por scripts/android-app.sh.
        android: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/android")),
        on_upload: Some(Arc::new(|m| println!("chegou: {} ({:?}, {} bytes)", m.name, m.kind, m.size_bytes))),
        ..Config::new("Demo", port)
    };
    let server = lumen_server::start(engine.clone(), cfg).await?;
    println!("http://{}", server.addr);
    println!("token: {token}");
    println!("controle pelo navegador: http://{}/controle (código {pin})", server.addr);
    println!("mídia: {}", media.display());

    let mut line = String::new();
    while std::io::stdin().read_line(&mut line)? > 0 {
        let l = line.trim();
        let cmd = match l.split_once(' ').unwrap_or((l, "")) {
            ("n", _) => Some(Command::Next),
            ("p", _) => Some(Command::Prev),
            ("b", _) => Some(Command::ToggleMode { mode: OutputMode::Black }),
            ("c", _) => engine.snapshot().cameras.first().map(|c| Command::ShowCamera { id: c.id.clone() }),
            ("h", _) => Some(Command::HideCamera),
            ("s", id) => Some(Command::SceneProgram { output: "transmissao".into(), scene: id.into() }),
            _ => None,
        };
        if let Some(c) = cmd {
            if let Err(e) = engine.apply(c) {
                eprintln!("{e}");
            }
        }
        // "f musician": muda a função de todos os aparelhos.
        if let Some(name) = l.strip_prefix("f ") {
            let role = serde_json::from_value(name.into())?;
            let db = engine.db();
            let mut p = Pairing::load(&db)?;
            for t in p.devices.iter().map(|d| d.token.clone()).collect::<Vec<_>>() {
                p.set_role(&t, Some(role));
            }
            p.save(&db)?;
            drop(db);
            server.settings_changed();
        }
        println!("conectadas: {:?}", server.connected());
        line.clear();
    }
    Ok(())
}
