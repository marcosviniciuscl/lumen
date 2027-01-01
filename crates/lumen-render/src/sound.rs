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
    /// Posição do player na última conferência (ver `apply`).
    last_pos: Option<u64>,
    /// Última vez que conferiu a pausa e o mudo vindos de fora (ver `heal`).
    healed: Option<Instant>,
    /// Começo suave (ms): `Playback::level_at`.
    pub fade_ms: u64,
}

impl Follow {
    /// Arquivo novo: o próximo `apply` acerta a posição de qualquer jeito.
    pub fn reset(&mut self) {
        self.key = None;
        self.last_pos = None;
    }

    pub fn apply(&mut self, player: &mut Player, pb: &Playback, looped: bool, duration_ms: u64, audible: bool, now_ms: u64) {
        let key = (pb.playing, pb.position_ms, pb.at_ms);
        player.set_volume(pb.level_at(now_ms, self.fade_ms), !audible || pb.muted);
        let changed = self.key != Some(key);
        // Tocando, só corrige deriva grande (cada salto engasga o vídeo e o som).
        let check = pb.playing && self.last.is_none_or(|t| t.elapsed() > Duration::from_secs(5));
        if changed || check {
            let tol = if changed { 400 } else if audible { 3000 } else { 1500 };
            let at = player.position_ms();
            // Player parado no mesmo ponto (aparelho de som travado, arquivo sem o que tocar):
            // pular de novo a cada 5 s não adianta, só enche o registro.
            let stalled = !changed && at.is_some() && at == self.last_pos;
            // Sem posição = o arquivo ainda carrega: a libmpv recusaria o `seek`. Ele já abre no
            // ponto certo (`start_ms` no `load_at`).
            match (target_ms(pb, looped, duration_ms, now_ms), at) {
                (Some(want), Some(at)) if at.abs_diff(want) > tol && !stalled => player.seek_ms(want),
                _ => {}
            }
            // Tocar/pausar só quando o comando muda (antes ia a cada 5 s: "toca" no registro).
            if changed {
                player.set_paused(!pb.playing);
            }
            self.key = Some(key);
            self.last = Some(Instant::now());
            self.last_pos = at;
        }
        if self.healed.is_none_or(|t| t.elapsed() > Duration::from_millis(300)) {
            self.healed = Some(Instant::now());
            let should_play = pb.playing && target_ms(pb, looped, duration_ms, now_ms).is_some();
            heal(player, should_play, audible && !pb.muted);
        }
    }
}

/// Desfaz o que pararam por fora do Lumen:
/// - a pausa: a libmpv pausa sozinha no fim do arquivo (`keep-open`). Tocar de novo a mesma
///   mídia volta ao começo, mas o `seek` é assíncrono e a pausa tirada antes de ele terminar
///   volta na hora: ficava mudo e parado (pulando a cada 5 s) até o próximo comando;
/// - o mudo: o sistema de som pode pôr o player no mudo (o PipeWire lembra o mudo por tipo de
///   som). `own_volume` evita isso na origem; aqui sai o que passar, quantas vezes voltar.
pub fn heal(player: &mut Player, should_play: bool, audible: bool) {
    // A posição por último: perguntar espera a libmpv.
    if should_play && player.flag("pause") == Some(true) && player.flag("eof-reached") != Some(true) && player.position_ms().is_some() {
        tracing::debug!(target: "lumen::video", "a libmpv pausou sozinha: tocando de novo");
        player.set_paused(false);
    }
    if audible && player.system_mute() == Some(true) {
        tracing::debug!(target: "lumen::video", "o sistema de som pôs no mudo: tirando");
        player.clear_system_mute();
    }
}

/// O volume e o mudo do Lumen são só os do Lumen: o sistema de som não guarda nem devolve os dele.
///
/// O WirePlumber lembra volume e mudo por tipo de som (`media.role`), não por programa. As prévias
/// mudas da janela (GStreamer, pela entrada do PulseAudio) gravavam "vídeo = mudo", e o próximo
/// vídeo do telão abria mudo; com a música era igual. `state.restore-props = false` nos sons deste
/// programa e nos que ele abre (WebKit, Electron) tira os dois lados.
///
/// Chame no começo do `main`, antes de qualquer thread. Fora do Linux não muda nada.
pub fn own_volume() {
    #[cfg(target_os = "linux")]
    {
        std::env::set_var("PIPEWIRE_PROPS", pipewire_props(std::env::var("PIPEWIRE_PROPS").ok().as_deref()));
        std::env::set_var("PULSE_PROP", pulse_prop(std::env::var("PULSE_PROP").ok().as_deref()));
    }
}

#[cfg(any(target_os = "linux", test))]
const RESTORE: &str = "state.restore-props";

/// `PIPEWIRE_PROPS` com a nossa chave (o que a pessoa já tiver posto continua).
#[cfg(any(target_os = "linux", test))]
fn pipewire_props(current: Option<&str>) -> String {
    let now = current.unwrap_or("").trim();
    if now.contains(RESTORE) {
        return now.to_string();
    }
    let rest = now.strip_prefix('{').and_then(|r| r.strip_suffix('}')).unwrap_or(now).trim();
    if rest.is_empty() { format!("{{ {RESTORE} = false }}") } else { format!("{{ {rest} {RESTORE} = false }}") }
}

/// O mesmo para quem usa a entrada do PulseAudio.
#[cfg(any(target_os = "linux", test))]
fn pulse_prop(current: Option<&str>) -> String {
    let now = current.unwrap_or("").trim();
    if now.contains(RESTORE) {
        return now.to_string();
    }
    format!("{now} {RESTORE}=false").trim_start().to_string()
}

/// Onde abrir o arquivo (`Player::load_at`): onde ele deveria estar agora; já acabou, no fim
/// (antes, um arquivo que tinha acabado tocava de novo do começo ao reabrir).
pub fn start_ms(pb: &Playback, looped: bool, duration_ms: u64, now_ms: u64) -> u64 {
    target_ms(pb, looped, duration_ms, now_ms).unwrap_or(duration_ms)
}

/// Onde o player deveria estar. `None`: o arquivo (sem repetir) já acabou e
/// não há para onde pular (antes, pulava para depois do fim a cada 5 s).
fn target_ms(pb: &Playback, looped: bool, duration_ms: u64, now_ms: u64) -> Option<u64> {
    let pos = pb.position_at(now_ms);
    match (looped, duration_ms) {
        (_, 0) => Some(pos),
        (true, d) => Some(pos % d),
        (false, d) if pos + 500 >= d => None,
        (false, _) => Some(pos),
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
            if let Err(e) = self.player.load_at(path, looped, start_ms(pb, looped, duration_ms, now_ms)) {
                tracing::warn!("som: {e}");
            }
            self.file = path.to_string();
            self.follow.reset();
        }
        self.player.drain_events();
        self.follow.apply(&mut self.player, pb, looped, duration_ms, true, now_ms);
    }

    /// Começo suave, em ms (0 = na hora).
    pub fn set_fade(&mut self, ms: u64) {
        self.follow.fade_ms = ms;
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

/// Efeitos curtos (sons do quiz): um player por som, já carregado e parado no começo. Assim a
/// saída de som fica aberta: reabrir a cada batida às vezes demorava até 1 s (o relógio
/// atrasava) e engolia o começo do som.
pub struct Effects {
    players: Vec<Player>,
}

impl Effects {
    /// Um player para cada arquivo de `files`; `play(i)` toca o `files[i]`.
    pub fn new(api: Arc<Api>, device: Option<&str>, files: &[String]) -> Result<Self> {
        let opts = PlayerOptions { audio: true, hwdec: false, video: false, device: device.map(str::to_string) };
        let mut players = Vec::new();
        for f in files {
            let mut p = Player::new(api.clone(), &opts)?;
            // Carrega parado (o `keep-open` segura o arquivo no fim, sem fechar a saída de som).
            p.set("pause", "yes");
            p.load(f, false)?;
            players.push(p);
        }
        Ok(Self { players })
    }

    /// Toca o som `i` desde o começo, no volume (0 a 100).
    pub fn play(&mut self, i: usize, volume: u8) {
        let Some(p) = self.players.get_mut(i) else { return };
        p.set_volume(volume, false);
        p.set("pause", "yes");
        if let Err(e) = p.command(&["seek", "0", "absolute", "exact"]) {
            tracing::warn!("som do quiz: {e}");
            return;
        }
        // A volta ao começo é assíncrona: soltar a pausa antes dela terminar, parado no fim do
        // arquivo, pausava de novo na hora (o som saía mudo). Espera (é um arquivo local: ms).
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_millis(80) {
            let at_start = p.get_string("time-pos").and_then(|t| t.parse::<f64>().ok()).is_some_and(|t| t < 0.02);
            if at_start && p.get_flag("eof-reached") != Some(true) {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        p.set("pause", "no");
        heal(p, false, volume > 0);
    }

    /// Esvazia os avisos da libmpv (chame de tempos em tempos).
    pub fn drain(&mut self) {
        for p in &mut self.players {
            p.drain_events();
        }
    }

    pub fn set_device(&mut self, device: Option<&str>) {
        for p in &mut self.players {
            p.set_device(device);
        }
    }
}

/// Bipe curto no aparelho escolhido (botão "Testar o som"). Espera terminar.
pub fn test_tone(api: Arc<Api>, device: Option<&str>) -> Result<()> {
    let mut t = Track::new(api, device)?;
    t.player.load("av://lavfi:sine=frequency=660:duration=0.7", false)?;
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(100));
        t.player.drain_events();
        heal(&mut t.player, false, true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toca o mesmo efeito várias vezes (precisa da libmpv e de um aparelho de som; o
    /// `LUMEN_TEST_AUDIO` escolhe qual, ex. `pipewire/lumen_teste`).
    #[test]
    #[ignore]
    fn effects_play_again() {
        let Some(api) = crate::mpv::api() else { return };
        let dev = std::env::var("LUMEN_TEST_AUDIO").ok();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/desktop/src/lib/assets/sons/");
        let files = vec![format!("{dir}tique.wav"), format!("{dir}taque.wav")];
        let mut fx = Effects::new(api, dev.as_deref(), &files).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        for i in 0..12 {
            fx.play(i % 2, 100);
            fx.drain();
            std::thread::sleep(Duration::from_millis(1000));
        }
    }

    #[test]
    fn keeps_what_was_already_in_the_sound_variables() {
        assert_eq!(pipewire_props(None), "{ state.restore-props = false }");
        assert_eq!(pipewire_props(Some("{ node.latency = 256/48000 }")), "{ node.latency = 256/48000 state.restore-props = false }");
        assert_eq!(pipewire_props(Some("{ state.restore-props = true }")), "{ state.restore-props = true }");
        assert_eq!(pulse_prop(None), "state.restore-props=false");
        assert_eq!(pulse_prop(Some("media.role=video")), "media.role=video state.restore-props=false");
        // Aberto de novo por ele mesmo: não repete.
        assert_eq!(pulse_prop(Some(&pulse_prop(None))), pulse_prop(None));
    }

    #[test]
    fn does_not_jump_past_the_end_of_a_finished_video() {
        // Vídeo de 51 s posto no ar no instante 0 e que ninguém parou.
        let pb = Playback { playing: true, position_ms: 0, at_ms: 0, ..Default::default() };
        assert_eq!(target_ms(&pb, false, 51_000, 10_000), Some(10_000));
        assert_eq!(target_ms(&pb, false, 51_000, 57_000), None);
        // Repetindo, volta para o começo; sem saber a duração, segue o relógio.
        assert_eq!(target_ms(&pb, true, 51_000, 57_000), Some(6_000));
        assert_eq!(target_ms(&pb, false, 0, 57_000), Some(57_000));
    }
}
