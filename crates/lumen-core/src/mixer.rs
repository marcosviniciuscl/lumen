//! Tela de Som: por onde sai cada som (saídas) e para onde vai cada tipo de som (canais).
//!
//! A saída da igreja e a do técnico existem sempre; o aparelho delas é o `audio_device` e o
//! `tech_device` das configurações gerais. As outras a pessoa cria.

use serde::{Deserialize, Serialize};

use crate::settings::GeneralSettings;

pub const CHURCH: &str = "igreja";
pub const TECH: &str = "tecnico";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoundOut {
    pub id: String,
    pub name: String,
    /// `name` do aparelho da libmpv. Na da igreja, `None` = o padrão do sistema; nas outras,
    /// `None` = nenhum (muda). Na da igreja e na do técnico vale o das configurações gerais.
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default = "full")]
    pub volume: u8,
}

fn full() -> u8 {
    100
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Video,
    Music,
    Quiz,
    Browser,
}

/// Saídas de cada canal (ids). O Visualizar não está aqui: só toca na do técnico.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Routes {
    pub video: Vec<String>,
    pub music: Vec<String>,
    pub quiz: Vec<String>,
    pub browser: Vec<String>,
}

impl Default for Routes {
    fn default() -> Self {
        let church = || vec![CHURCH.to_string()];
        Self { video: church(), music: church(), quiz: church(), browser: church() }
    }
}

/// Um programa do computador que a pessoa já ajustou (chave "Passar o som do computador").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgramSound {
    pub name: String,
    #[serde(default = "full")]
    pub volume: u8,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub routes: Vec<String>,
}

/// Quando o som de uma janela capturada sai nas caixas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// Só com a fonte no telão, como no OBS.
    #[default]
    OnAir,
    Always,
    Never,
}

/// O som de uma fonte capturada (janela ou tela).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceSound {
    /// Id da câmera (`pc-janela-…`).
    pub id: String,
    #[serde(default)]
    pub when: When,
    /// O programa de quem é o som. `None`: o da janela, achado pelo nome.
    #[serde(default)]
    pub program: Option<String>,
}

/// Uma janela ou tela capturada agora. `app`: o programa dela (vazio numa tela).
#[derive(Debug, Clone, PartialEq)]
pub struct Captured {
    pub id: String,
    pub app: String,
}

/// O programa da janela ("Google-chrome", "chrome.exe") é o do som ("Google Chrome")?
fn same_program(app: &str, label: &str) -> bool {
    let clean = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let app = app.to_lowercase();
    let app = app.strip_suffix(".exe").unwrap_or(&app);
    let app = if app == "msedge" { "microsoftedge" } else { app };
    // "firefox-esr" e "brave-browser": vale também a primeira palavra.
    let first = clean(app.split(['-', '_', ' ', '.']).next().unwrap_or_default());
    let (app, label) = (clean(app), clean(label));
    let inside = |a: &str, b: &str| a.len() >= 3 && b.contains(a);
    inside(&app, &label) || inside(&label, &app) || (first == label && !first.is_empty())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSettings {
    pub outs: Vec<SoundOut>,
    pub routes: Routes,
    /// Volume e mudo do navegador inteiro (cada página ainda tem o seu).
    pub browser_volume: u8,
    pub browser_muted: bool,
    pub preview_volume: u8,
    pub preview_muted: bool,
    /// O som do computador inteiro passa pelo Lumen (Linux com PipeWire e Windows).
    pub computer: bool,
    /// Segura o som alto demais: quantos dB abaixo do máximo os picos do vídeo, da música e do quiz
    /// podem chegar. 0 = não segura.
    pub limit: u8,
    /// Os programas já ajustados. Um novo começa só no técnico (`program`).
    pub programs: Vec<ProgramSound>,
    /// As fontes capturadas que a pessoa ajustou. Sem ajuste, uma janela é `OnAir`.
    pub sources: Vec<SourceSound>,
}

impl Default for SoundSettings {
    fn default() -> Self {
        let out = |id: &str, name: &str| SoundOut { id: id.into(), name: name.into(), device: None, volume: 100 };
        Self {
            outs: vec![out(CHURCH, "Igreja"), out(TECH, "Técnico")],
            routes: Routes::default(),
            browser_volume: 100,
            browser_muted: false,
            preview_volume: 100,
            preview_muted: false,
            computer: false,
            limit: 3,
            programs: vec![],
            sources: vec![],
        }
    }
}

/// Um lugar onde um canal toca agora.
#[derive(Debug, Clone, PartialEq)]
pub struct Play {
    pub id: String,
    pub device: Option<String>,
    pub volume: u8,
}

/// Nome do aparelho sem o jeito de chegar nele ("pipewire/x" e "pulse/x" são o mesmo).
pub fn sink(device: &str) -> &str {
    device.split_once('/').map_or(device, |(_, s)| s)
}

impl GeneralSettings {
    /// As saídas, com o aparelho de cada uma. A da igreja vem primeiro.
    pub fn sound_outs(&self) -> Vec<SoundOut> {
        let base = SoundSettings::default().outs;
        let mut list: Vec<SoundOut> = base
            .iter()
            .map(|b| self.sound.outs.iter().find(|o| o.id == b.id).unwrap_or(b).clone())
            .collect();
        list[0].device = self.audio_device.clone();
        list[1].device = self.tech_device.clone();
        list.extend(self.sound.outs.iter().filter(|o| o.id != CHURCH && o.id != TECH).cloned());
        list
    }

    fn out_volume(&self, id: &str) -> u8 {
        self.sound_outs().iter().find(|o| o.id == id).map_or(100, |o| o.volume.min(100))
    }

    pub fn tech_volume(&self) -> u8 {
        self.out_volume(TECH)
    }

    fn route(&self, c: Channel) -> &[String] {
        let r = &self.sound.routes;
        match c {
            Channel::Video => &r.video,
            Channel::Music => &r.music,
            Channel::Quiz => &r.quiz,
            Channel::Browser => &r.browser,
        }
    }

    /// Volume do canal na saída da igreja (0 = não vai para ela).
    pub fn church_volume(&self, c: Channel) -> u8 {
        if self.route(c).iter().any(|i| i == CHURCH) { self.out_volume(CHURCH) } else { 0 }
    }

    /// As outras saídas onde o canal toca agora, sem repetir aparelho (tocaria dobrado) e sem as
    /// desligadas: sem o aparelho, o sistema mandaria o som para a saída padrão. `found`: aparelhos
    /// ligados; `default`: a saída padrão do sistema, quando se sabe.
    pub fn extra_plays(&self, c: Channel, found: &[String], default: Option<&str>) -> Vec<Play> {
        self.plays(self.route(c), found, default)
    }

    fn plays(&self, route: &[String], found: &[String], default: Option<&str>) -> Vec<Play> {
        let outs = self.sound_outs();
        let church = outs[0].device.as_deref().or(default).map(sink).map(str::to_string);
        let in_church = route.iter().any(|i| i == CHURCH);
        let mut used: Vec<String> = vec![];
        let mut plays = vec![];
        for o in outs.iter().skip(1).filter(|o| route.contains(&o.id)) {
            let Some(d) = o.device.as_deref().filter(|d| found.iter().any(|f| f == d)) else { continue };
            let s = sink(d).to_string();
            // O som do técnico nunca sai na caixa da igreja.
            let same = church.as_deref() == Some(&s) && (in_church || o.id == TECH);
            if same || used.contains(&s) {
                continue;
            }
            used.push(s);
            plays.push(Play { id: o.id.clone(), device: o.device.clone(), volume: o.volume.min(100) });
        }
        plays
    }
}

impl GeneralSettings {
    /// O ajuste de um programa do computador. Novo: só no técnico, para nada sair na igreja sem querer.
    pub fn program(&self, name: &str) -> ProgramSound {
        let saved = self.sound.programs.iter().find(|p| p.name == name).cloned();
        saved.unwrap_or_else(|| ProgramSound { name: name.into(), volume: 100, muted: false, routes: vec![TECH.into()] })
    }

    /// As fontes capturadas que mandam no som de um programa, e quando cada uma o deixa sair.
    pub fn sources_of(&self, program: &str, captured: &[Captured]) -> Vec<(String, When)> {
        let rule = |c: &Captured| {
            let s = self.sound.sources.iter().find(|s| s.id == c.id);
            let mine = match s.and_then(|s| s.program.as_deref()) {
                Some(p) => p == program,
                None => !c.app.is_empty() && same_program(&c.app, program),
            };
            mine.then(|| (c.id.clone(), s.map(|s| s.when).unwrap_or_default()))
        };
        captured.iter().filter_map(rule).collect()
    }

    /// O programa pode sair nas caixas agora? `None`: nenhuma fonte manda nele. `air`: fontes no telão.
    pub fn let_out(&self, program: &str, captured: &[Captured], air: &[String]) -> Option<bool> {
        let l = self.sources_of(program, captured);
        (!l.is_empty()).then(|| l.iter().any(|(id, w)| *w == When::Always || (*w == When::OnAir && air.contains(id))))
    }

    /// Onde um programa toca agora, com o volume dele já na conta. Como no `extra_plays`, nunca dobra
    /// um aparelho nem deixa o técnico sair na caixa da igreja.
    ///
    /// `follow`: o som segue uma fonte capturada, e este é o quanto ele sai (0 a 1, para entrar e sair
    /// suave). Vai às saídas marcadas ou, sem nenhuma além do técnico, à da igreja. O técnico ouve
    /// sempre. Com 0 a saída continua na lista, aberta e muda, para o som entrar na hora.
    pub fn program_plays(&self, name: &str, found: &[String], follow: Option<f32>) -> Vec<Play> {
        let mut p = self.program(name);
        if follow.is_some() && p.routes.iter().all(|r| r == TECH) {
            p.routes.push(CHURCH.into());
        }
        if p.muted {
            return vec![];
        }
        let mut list = vec![];
        if p.routes.iter().any(|r| r == CHURCH) {
            list.push(Play { id: CHURCH.into(), device: self.audio_device.clone(), volume: self.out_volume(CHURCH) });
        }
        list.extend(self.plays(&p.routes, found, None));
        for l in &mut list {
            l.volume = (l.volume as u32 * p.volume.min(100) as u32 / 100) as u8;
            if let Some(f) = follow.filter(|_| l.id != TECH) {
                l.volume = (l.volume as f32 * f.clamp(0.0, 1.0)).round() as u8;
            }
        }
        if follow.is_some() {
            // A que não muda primeiro: no Windows, é ela que fica sendo a saída do programa.
            list.sort_by_key(|l| l.id != TECH);
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(id: &str, device: &str) -> SoundOut {
        SoundOut { id: id.into(), name: id.into(), device: Some(device.into()), volume: 70 }
    }

    #[test]
    fn old_settings_play_only_in_the_church() {
        let g: GeneralSettings = serde_json::from_str(r#"{"audio_device":"pipewire/p2"}"#).unwrap();
        for c in [Channel::Video, Channel::Music, Channel::Quiz, Channel::Browser] {
            assert_eq!(g.church_volume(c), 100);
            assert!(g.extra_plays(c, &["pipewire/p2".into()], None).is_empty());
        }
        let outs = g.sound_outs();
        assert_eq!((outs.len(), outs[0].device.as_deref()), (2, Some("pipewire/p2")));
    }

    #[test]
    fn new_programs_stay_out_of_the_church() {
        let found: Vec<String> = ["pipewire/p2", "pipewire/usb"].map(String::from).to_vec();
        let mut g = GeneralSettings { audio_device: Some("pipewire/p2".into()), ..Default::default() };
        let plays = |g: &GeneralSettings, n| g.program_plays(n, &found, None).into_iter().map(|p| (p.id, p.volume)).collect::<Vec<_>>();
        assert!(plays(&g, "Chrome").is_empty(), "sem técnico, um programa novo não toca");
        g.tech_device = Some("pipewire/p2".into());
        assert!(plays(&g, "Chrome").is_empty(), "técnico na caixa da igreja não toca");
        g.tech_device = Some("pipewire/usb".into());
        assert_eq!(plays(&g, "Chrome"), [("tecnico".to_string(), 100)]);
        g.sound.outs[0].volume = 50;
        g.sound.programs.push(ProgramSound { name: "VLC".into(), volume: 80, muted: false, routes: vec!["igreja".into(), "tecnico".into()] });
        assert_eq!(plays(&g, "VLC"), [("igreja".to_string(), 40), ("tecnico".to_string(), 80)]);
        g.sound.programs[0].muted = true;
        assert!(plays(&g, "VLC").is_empty());
    }

    #[test]
    fn extra_outputs_never_double_nor_leak() {
        let found: Vec<String> = ["pipewire/p2", "pipewire/usb", "pulse/p2"].map(String::from).to_vec();
        let mut g = GeneralSettings { tech_device: Some("pipewire/p2".into()), ..Default::default() };
        g.sound.outs.push(out("fora", "pipewire/usb"));
        g.sound.outs.push(out("outra", "pipewire/usb"));
        g.sound.outs.push(out("solta", "pipewire/sumiu"));
        g.sound.routes.video = ["igreja", "tecnico", "fora", "outra", "solta"].map(String::from).to_vec();
        let ids = |g: &GeneralSettings, d| g.extra_plays(Channel::Video, &found, d).into_iter().map(|p| p.id).collect::<Vec<_>>();
        // O técnico é a saída padrão (a da igreja), "outra" repete a placa e "solta" está desligada.
        assert_eq!(ids(&g, Some("p2")), ["fora"]);
        assert_eq!(ids(&g, Some("hdmi")), ["tecnico", "fora"]);
        // Fora da igreja, o técnico continua sem poder tocar na placa dela.
        g.sound.routes.video.remove(0);
        g.audio_device = Some("pulse/p2".into());
        assert_eq!(ids(&g, None), ["fora"]);
        assert_eq!(g.church_volume(Channel::Video), 0);
        assert_eq!(g.extra_plays(Channel::Video, &found, None)[0].volume, 70);
    }

    #[test]
    fn a_captured_window_brings_its_sound_along() {
        let mut g = GeneralSettings { audio_device: Some("pipewire/p2".into()), tech_device: Some("pipewire/usb".into()), ..Default::default() };
        let found = ["pipewire/p2".to_string(), "pipewire/usb".into()];
        let cap = [Captured { id: "pc-janela-google-chrome".into(), app: "Google-chrome".into() }, Captured { id: "pc-tela-0".into(), app: String::new() }];
        let air = ["pc-janela-google-chrome".to_string()];
        assert_eq!(g.let_out("VLC media player", &cap, &air), None, "programa sem janela capturada não muda");
        assert_eq!(g.let_out("Google Chrome", &cap, &[]), Some(false));
        assert_eq!(g.let_out("Google Chrome", &cap, &air), Some(true));

        // Fora do telão só o técnico ouve; no telão, a igreja também, sem marcar nada.
        let vol = |g: &GeneralSettings, f| g.program_plays("Google Chrome", &found, f).iter().map(|p| (p.id.clone(), p.volume)).collect::<Vec<_>>();
        assert_eq!(vol(&g, None), [(TECH.to_string(), 100)]);
        assert_eq!(vol(&g, Some(0.0)), [(TECH.to_string(), 100), (CHURCH.to_string(), 0)]);
        assert_eq!(vol(&g, Some(0.5)), [(TECH.to_string(), 100), (CHURCH.to_string(), 50)]);

        let set = |g: &mut GeneralSettings, id: &str, when, program: Option<&str>| g.sound.sources = vec![SourceSound { id: id.into(), when, program: program.map(Into::into) }];
        set(&mut g, "pc-janela-google-chrome", When::Always, None);
        assert_eq!(g.let_out("Google Chrome", &cap, &[]), Some(true));
        set(&mut g, "pc-janela-google-chrome", When::Never, None);
        assert_eq!(g.let_out("Google Chrome", &cap, &air), Some(false));
        // Tela inteira: só com o programa escolhido.
        set(&mut g, "pc-tela-0", When::OnAir, Some("VLC media player"));
        assert_eq!(g.let_out("VLC media player", &cap, &["pc-tela-0".into()]), Some(true));
    }

    #[test]
    fn window_and_sound_names_match() {
        for (app, label) in [("Google-chrome", "Google Chrome"), ("chrome.exe", "Google Chrome"), ("msedge.exe", "Microsoft Edge"), ("firefox-esr", "Firefox"), ("vlc", "VLC media player (LibVLC 3.0.21)"), ("Brave-browser", "Brave")] {
            assert!(same_program(app, label), "{app} · {label}");
        }
        assert!(!same_program("Google-chrome", "Firefox") && !same_program("", "VLC") && !same_program("vlc", ""));
    }
}
