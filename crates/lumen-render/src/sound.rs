//! Som sem imagem: a música e o som do vídeo quando o telão principal não
//! toca. Um player da libmpv sem vídeo, no aparelho de som escolhido em
//! Configurações › Vídeos e imagens.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use lumen_core::model::Playback;
use serde::{Deserialize, Serialize};

use crate::mpv::{Api, Player, PlayerOptions};

/// Um aparelho de som como a libmpv lista. `name` vai para `audio-device`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioDevice {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// Mantém o player no ponto do estado ao vivo: play, pausa, posição e volume.
#[derive(Debug, Default)]
pub struct Follow {
    key: Option<(bool, u64, u64)>,
    last: Option<Instant>,
}

impl Follow {
    /// Arquivo novo: o próximo `apply` acerta a posição de qualquer jeito.
    pub fn reset(&mut self) {
        self.key = None;
    }

    pub fn apply(&mut self, player: &mut Player, pb: &Playback, looped: bool, duration_ms: u64, audible: bool, now_ms: u64) {
        let key = (pb.playing, pb.position_ms, pb.at_ms);
        player.set_volume(pb.volume, !audible || pb.muted);
        let changed = self.key != Some(key);
        // Tocando, só corrige deriva grande (cada salto engasga o vídeo e o som).
        let check = pb.playing && self.last.is_none_or(|t| t.elapsed() > Duration::from_secs(5));
        if changed || check {
            let tol = if changed { 400 } else if audible { 3000 } else { 1500 };
            let pos = pb.position_at(now_ms);
            let want = if looped && duration_ms > 0 { pos % duration_ms } else { pos };
            match player.position_ms() {
                Some(at) if at.abs_diff(want) > tol => player.seek_ms(want),
                None if changed => player.seek_ms(want),
                _ => {}
            }
            player.set_paused(!pb.playing);
            self.key = Some(key);
            self.last = Some(Instant::now());
        }
    }
}

/// Um arquivo tocando só o som.
pub struct Track {
    player: Player,
    file: String,
    follow: Follow,
}

impl Track {
    pub fn new(api: Arc<Api>, device: Option<&str>) -> Result<Self> {
        let opts = PlayerOptions { audio: true, hwdec: false, video: false, device: device.map(str::to_string) };
        Ok(Self { player: Player::new(api, &opts)?, file: String::new(), follow: Follow::default() })
    }

    /// Toca `path` acompanhando `pb` (chame de novo a cada estado ou de tempos em tempos).
    pub fn follow(&mut self, path: &str, looped: bool, pb: &Playback, duration_ms: u64, now_ms: u64) {
        if self.file != path {
            if let Err(e) = self.player.load(path, looped) {
                tracing::warn!("som: {e}");
            }
            self.file = path.to_string();
            self.follow.reset();
        }
        self.player.drain_events();
        self.follow.apply(&mut self.player, pb, looped, duration_ms, true, now_ms);
    }

    pub fn stop(&mut self) {
        if !self.file.is_empty() {
            self.player.stop();
            self.file.clear();
            self.follow.reset();
        }
        self.player.drain_events();
    }

    pub fn set_device(&mut self, device: Option<&str>) {
        self.player.set_device(device);
    }

    pub fn devices(&self) -> Vec<AudioDevice> {
        self.player.audio_devices()
    }
}

/// Bipe curto no aparelho escolhido (botão "Testar o som"). Espera terminar.
pub fn test_tone(api: Arc<Api>, device: Option<&str>) -> Result<()> {
    let mut t = Track::new(api, device)?;
    t.player.load("av://lavfi:sine=frequency=660:duration=0.7", false)?;
    std::thread::sleep(Duration::from_millis(1200));
    t.player.drain_events();
    Ok(())
}
