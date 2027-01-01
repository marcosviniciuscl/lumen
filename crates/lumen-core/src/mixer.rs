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
        let outs = self.sound_outs();
        let route = self.route(c);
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
}
