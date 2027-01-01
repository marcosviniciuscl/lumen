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

/// Saída de mentira onde o navegador embutido toca; de lá o som vai às saídas escolhidas.
pub const BROWSER_SINK: &str = "lumen_navegador";

/// Os medidores da tela de Som. Quem toca escreve; a interface lê (`levels`).
pub mod meter {
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
    use std::sync::OnceLock;
    use std::time::Instant;

    pub const VIDEO: usize = 0;
    pub const MUSIC: usize = 1;
    pub const QUIZ: usize = 2;
    pub const BROWSER: usize = 3;
    pub const PREVIEW: usize = 4;
    const N: usize = 5;

    static LEVEL: [AtomicU32; N] = [const { AtomicU32::new(0) }; N];
    static AT: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    static WATCHED: AtomicU64 = AtomicU64::new(0);

    /// ms desde o começo do programa (nunca 0).
    fn now() -> u64 {
        static T0: OnceLock<Instant> = OnceLock::new();
        T0.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
    }

    /// De 0 (silêncio, -60 dB) a 1 (o máximo), já com o volume (em %, na curva da libmpv).
    pub fn scale(db: f32, volume: f32) -> f32 {
        if volume <= 0.0 || !db.is_finite() {
            return 0.0;
        }
        ((db + 60.0 * (volume / 100.0).log10() + 60.0) / 60.0).clamp(0.0, 1.0)
    }

    pub fn put(channel: usize, level: f32) {
        LEVEL[channel].store(level.to_bits(), Relaxed);
        AT[channel].store(now(), Relaxed);
    }

    /// O som de cada canal agora. Quem parou de escrever está em silêncio.
    pub fn levels() -> [f32; N] {
        let t = now();
        WATCHED.store(t, Relaxed);
        std::array::from_fn(|i| {
            let at = AT[i].load(Relaxed);
            if at != 0 && t.saturating_sub(at) < 350 { f32::from_bits(LEVEL[i].load(Relaxed)) } else { 0.0 }
        })
    }

    /// Alguém está olhando os medidores?
    pub fn watched() -> bool {
        let w = WATCHED.load(Relaxed);
        w != 0 && now().saturating_sub(w) < 1500
    }
}

/// Onde o som principal de um canal está, para as outras saídas andarem junto com ele.
#[derive(Debug, Default)]
pub struct Lead(std::sync::Mutex<Option<(f64, Instant)>>);

/// O som do vídeo, quando quem toca é o telão.
pub static SCREEN: Lead = Lead::new();

impl Lead {
    pub const fn new() -> Self {
        Self(std::sync::Mutex::new(None))
    }

    fn set(&self, at: Option<(f64, Instant)>) {
        if let Ok(mut l) = self.0.lock() {
            *l = at;
        }
    }

    /// Ponto do arquivo (s) agora. `None`: ninguém tocou nos últimos 2 s.
    pub fn now(&self) -> Option<f64> {
        let (pos, t) = (*self.0.lock().ok()?)?;
        let ago = t.elapsed().as_secs_f64();
        (ago < 2.0).then_some(pos + ago)
    }
}

/// Como uma saída a mais alcança a principal.
#[derive(Debug, PartialEq)]
enum Catch {
    /// Velocidade do som: de 0,98 a 1,02, sem ninguém notar.
    Speed(f64),
    Jump,
}

/// A diferença entre os dois pontos. Num arquivo que repete (`lap`: a duração), o fim e o começo são
/// vizinhos: sem isso, a cada volta a saída pulava à toa.
fn gap(want: f64, here: f64, lap: Option<f64>) -> f64 {
    let d = want - here;
    match lap.filter(|l| *l > 0.0) {
        Some(l) => (d + l / 2.0).rem_euclid(l) - l / 2.0,
        None => d,
    }
}

/// `behind`: quantos segundos a saída está atrás da principal (negativo = na frente).
fn catch_up(behind: f64) -> Catch {
    if behind.abs() > 0.4 {
        Catch::Jump
    } else if behind.abs() < 0.012 {
        Catch::Speed(1.0)
    } else {
        Catch::Speed(1.0 + (behind * 0.25).clamp(-0.02, 0.02))
    }
}

/// Mantém o player no ponto do estado ao vivo: play, pausa, posição e volume.
#[derive(Debug)]
pub struct Follow {
    key: Option<(bool, u64, u64)>,
    last: Option<Instant>,
    /// Posição do player na última conferência (ver `apply`).
    last_pos: Option<u64>,
    /// Última vez que conferiu a pausa e o mudo vindos de fora (ver `heal`).
    healed: Option<Instant>,
    /// Começo suave (ms): `Playback::level_at`.
    pub fade_ms: u64,
    /// Volume da saída (0 a 1), por cima do volume do canal. 0 = mudo.
    pub gain: f32,
    /// Quanto a cena no ar deixa deste som (0 a 1). Entra no medidor; o `gain` não.
    pub scene: f32,
    /// Som principal do canal: escreve o medidor e onde está.
    pub main: Option<(usize, &'static Lead)>,
    asked: Option<Instant>,
    /// O arquivo vem de um celular pelo Wi-Fi (`lumen_core::remote`).
    pub remote: bool,
    /// Conferência da rede, e a última vez que o arquivo foi aberto.
    net: Option<Instant>,
    opened: Option<Instant>,
}

impl Default for Follow {
    fn default() -> Self {
        Self { key: None, last: None, last_pos: None, healed: None, fade_ms: 0, gain: 1.0, scene: 1.0, main: None, asked: None, remote: false, net: None, opened: None }
    }
}

impl Follow {
    /// Arquivo novo: o próximo `apply` acerta a posição de qualquer jeito.
    pub fn reset(&mut self) {
        self.key = None;
        self.last_pos = None;
        self.net = None;
        self.opened = Some(Instant::now());
    }

    pub fn apply(&mut self, player: &mut Player, pb: &Playback, looped: bool, duration_ms: u64, audible: bool, now_ms: u64) {
        let key = (pb.playing, pb.position_ms, pb.at_ms);
        let level = pb.level_at(now_ms, self.fade_ms);
        let gain = self.gain * self.scene;
        let audible = audible && gain > 0.0;
        player.set_volume((level as f32 * gain).round() as u8, !audible || pb.muted);
        self.tell(player, pb, level);
        if self.remote && pb.playing {
            self.network(player, pb, looped, duration_ms, now_ms);
        }
        let changed = self.key != Some(key);
        // Tocando, só corrige deriva grande (cada salto engasga o vídeo e o som).
        let check = pb.playing && self.last.is_none_or(|t| t.elapsed() > Duration::from_secs(5));
        if changed || check {
            // Pela rede, um salto custa esperar de novo: o estado é que segue o player (`network`).
            let tol = if self.remote { 1500 } else if changed { 400 } else if audible { 3000 } else { 1500 };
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

    /// Vídeo do celular: enquanto falta rede, avisa o núcleo para o relógio esperar; se o arquivo
    /// foi cortado no meio (o celular saiu da rede), abre de novo de onde parou até conseguir.
    fn network(&mut self, player: &mut Player, pb: &Playback, looped: bool, duration_ms: u64, now_ms: u64) {
        if self.net.is_some_and(|t| t.elapsed() < Duration::from_millis(200)) {
            return;
        }
        self.net = Some(Instant::now());
        // Sem `eof-reached` = ainda abrindo (ou não abriu).
        let end = player.flag("eof-reached");
        let here = pb.position_at(now_ms);
        let cut = end == Some(true) && (duration_ms == 0 || here + 2000 < duration_ms);
        if end.is_some() && !cut && player.flag("paused-for-cache") != Some(true) {
            return;
        }
        let at = player.position_ms().filter(|_| end.is_some()).unwrap_or(pb.position_ms);
        if self.main.is_some() {
            lumen_core::remote::waiting(at, pb.at_ms);
        }
        // Abrindo, dá tempo de a libmpv desistir sozinha (`network-timeout`).
        let patience = if end.is_none() { 12 } else { 2 };
        if (cut || end.is_none()) && self.opened.is_none_or(|t| t.elapsed() > Duration::from_secs(patience)) {
            self.opened = Some(Instant::now());
            player.reload(looped, at);
        }
    }

    /// Conta aos medidores e às outras saídas o que toca aqui.
    fn tell(&mut self, player: &mut Player, pb: &Playback, level: u8) {
        let Some((channel, lead)) = self.main else { return };
        let playing = pb.playing && player.flag("eof-reached") != Some(true);
        lead.set(player.sound_at().filter(|_| playing));
        if !playing {
            return;
        }
        let every = if meter::watched() { 60 } else { 250 };
        if self.asked.is_none_or(|t| t.elapsed() > Duration::from_millis(every)) {
            self.asked = Some(Instant::now());
            player.ask_sound();
        }
        let level = if pb.muted { 0.0 } else { level as f32 * self.scene };
        meter::put(channel, player.peak_db().map_or(0.0, |db| meter::scale(db, level)));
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

/// O que os sons do Lumen levam: sem volume guardado, e a marca de que são dele (`computer.rs`).
#[cfg(any(target_os = "linux", test))]
const OURS: [(&str, &str); 2] = [(RESTORE, "false"), (crate::computer::OWN, "true")];

/// `PIPEWIRE_PROPS` com as nossas chaves (o que a pessoa já tiver posto continua).
#[cfg(any(target_os = "linux", test))]
fn pipewire_props(current: Option<&str>) -> String {
    let now = current.unwrap_or("").trim();
    let mut all = now.strip_prefix('{').and_then(|r| r.strip_suffix('}')).unwrap_or(now).trim().to_string();
    for (k, v) in OURS.iter().filter(|(k, _)| !now.contains(k)) {
        all = format!("{all} {k} = {v}");
    }
    format!("{{ {} }}", all.trim())
}

/// O mesmo para quem usa a entrada do PulseAudio.
#[cfg(any(target_os = "linux", test))]
fn pulse_prop(current: Option<&str>) -> String {
    let now = current.unwrap_or("").trim();
    let mut all = now.to_string();
    for (k, v) in OURS.iter().filter(|(k, _)| !now.contains(k)) {
        all = format!("{all} {k}={v}");
    }
    all.trim().to_string()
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
    /// Última conferência com a saída principal e o último pulo (`chase`).
    chased: Option<Instant>,
    jumped: Option<Instant>,
}

impl Track {
    pub fn new(api: Arc<Api>, device: Option<&str>) -> Result<Self> {
        let opts = PlayerOptions { audio: true, hwdec: false, video: false, device: device.map(str::to_string) };
        Ok(Self { player: Player::new(api, &opts)?, file: String::new(), follow: Follow::default(), chased: None, jumped: None })
    }

    /// Toca `path` acompanhando `pb` (chame de novo a cada estado ou de tempos em tempos).
    pub fn follow(&mut self, path: &str, looped: bool, pb: &Playback, duration_ms: u64, now_ms: u64) {
        if self.file != path {
            if let Err(e) = self.player.load_at(path, looped, start_ms(pb, looped, duration_ms, now_ms)) {
                tracing::warn!("som: {e}");
            }
            self.file = path.to_string();
            self.follow.reset();
            self.follow.remote = path.starts_with("http://");
        }
        self.player.drain_events();
        self.follow.apply(&mut self.player, pb, looped, duration_ms, true, now_ms);
    }

    /// Este é o som principal do canal: mede e serve de guia às outras saídas.
    pub fn lead(&mut self, channel: usize, lead: &'static Lead) {
        self.follow.main = Some((channel, lead));
    }

    /// Volume da saída, de 0 a 1 (0 = mudo).
    pub fn set_gain(&mut self, gain: f32) {
        self.follow.gain = gain;
    }

    /// Quanto a cena no ar deixa deste som, de 0 a 1.
    pub fn set_scene(&mut self, k: f32) {
        self.follow.scene = k;
    }

    /// Anda junto com a saída principal, mudando a velocidade bem pouco. Chame depois do `follow`.
    /// Sem isso, cada aparelho toca no relógio dele, e quem ouve os dois escuta um eco.
    pub fn chase(&mut self, lead: &Lead, playing: bool, lap: Option<f64>) {
        if !playing || self.chased.is_some_and(|t| t.elapsed() < Duration::from_millis(200)) {
            return;
        }
        self.chased = Some(Instant::now());
        // A velocidade muda o tom junto (sem isso, a libmpv estica o som e ele treme).
        self.player.set("audio-pitch-correction", "no");
        if let (Some(want), Some((pos, t))) = (lead.now(), self.player.sound_at()) {
            let behind = gap(want, pos + t.elapsed().as_secs_f64(), lap);
            match catch_up(behind) {
                Catch::Speed(s) => self.player.set("speed", &format!("{s:.4}")),
                // Depois de pular, dá tempo de o som sair antes de conferir de novo.
                Catch::Jump if self.jumped.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) => {
                    self.jumped = Some(Instant::now());
                    self.player.set("speed", "1");
                    let to = lap.filter(|l| *l > 0.0).map_or(want, |l| want.rem_euclid(l));
                    self.player.seek_ms((to.max(0.0) * 1000.0) as u64);
                }
                Catch::Jump => {}
            }
        }
        self.player.ask_sound();
    }

    /// Ponto do arquivo (s) que se ouve agora aqui.
    pub fn heard(&self) -> Option<f64> {
        self.player.sound_at().map(|(p, t)| p + t.elapsed().as_secs_f64())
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

    /// Esvazia os avisos da libmpv (chame de tempos em tempos). `meter`: volume dos efeitos, na
    /// saída que mede.
    pub fn drain(&mut self, meter: Option<u8>) {
        let mut peak = None;
        for p in &mut self.players {
            p.drain_events();
            if let Some(volume) = meter.filter(|_| meter::watched() && p.get_flag("eof-reached") == Some(false) && p.get_flag("pause") == Some(false)) {
                p.ask_sound();
                let now = p.peak_db().map_or(0.0, |db| meter::scale(db, volume as f32));
                peak = Some(now.max(peak.unwrap_or(0.0)));
            }
        }
        if let Some(l) = peak {
            meter::put(meter::QUIZ, l);
        }
    }

    pub fn set_device(&mut self, device: Option<&str>) {
        for p in &mut self.players {
            p.set_device(device);
        }
    }
}

/// Bipe curto no aparelho escolhido (botão "Testar o som"). Espera terminar.
pub fn test_tone(api: Arc<Api>, device: Option<&str>, volume: u8) -> Result<()> {
    let mut t = Track::new(api, device)?;
    t.player.set_volume(volume, false);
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
            fx.drain(None);
            std::thread::sleep(Duration::from_millis(1000));
        }
    }

    #[test]
    fn meter_follows_the_volume() {
        assert_eq!(meter::scale(0.0, 100.0), 1.0);
        assert_eq!(meter::scale(-30.0, 100.0), 0.5);
        assert!((meter::scale(0.0, 50.0) - 0.7).abs() < 0.01, "metade do volume tira uns 18 dB");
        assert_eq!(meter::scale(f32::NEG_INFINITY, 100.0), 0.0);
        assert_eq!(meter::scale(0.0, 0.0), 0.0);
    }

    #[test]
    fn other_outputs_catch_up_gently() {
        assert_eq!(catch_up(0.005), Catch::Speed(1.0));
        assert_eq!(catch_up(0.2), Catch::Speed(1.02));
        assert!(matches!(catch_up(-0.04), Catch::Speed(s) if s < 1.0 && s > 0.98));
        assert_eq!(catch_up(-3.0), Catch::Jump);
        // Um já voltou ao começo e o outro ainda está no fim: 50 ms, não 10 s.
        assert!((gap(0.02, 9.97, Some(10.0)) - 0.05).abs() < 1e-9);
        assert!((gap(10.03, 0.01, Some(10.0)) - 0.02).abs() < 1e-9);
        assert_eq!(gap(8.0, 2.0, None), 6.0);
    }

    #[test]
    fn keeps_what_was_already_in_the_sound_variables() {
        assert_eq!(pipewire_props(None), "{ state.restore-props = false lumen.own = true }");
        assert_eq!(pipewire_props(Some("{ node.latency = 256/48000 }")), "{ node.latency = 256/48000 state.restore-props = false lumen.own = true }");
        assert_eq!(pipewire_props(Some("{ state.restore-props = true }")), "{ state.restore-props = true lumen.own = true }");
        assert_eq!(pulse_prop(None), "state.restore-props=false lumen.own=true");
        assert_eq!(pulse_prop(Some("media.role=video")), "media.role=video state.restore-props=false lumen.own=true");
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
