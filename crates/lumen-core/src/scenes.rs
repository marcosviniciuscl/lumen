//! Cenas: como as saídas que seguem as cenas (telão externo, transmissão,
//! retorno…) montam a imagem a partir de camadas (câmeras, projeção,
//! legenda, nome do pregador, logo).
//!
//! - Como no OBS, há **entradas** e cenas: uma camada de câmera mostra a entrada
//!   `source` (celular, webcam, tela, janela, página…), e a mesma entrada pode
//!   estar em várias cenas.
//! - Cada cena pode marcar quais sons saem com ela no telão ([`SceneDef::audio`]).
//! - Cada saída tem a sua **prévia** e o seu **ar** (como numa mesa de corte):
//!   monta na prévia e manda ao ar com corte seco ou transição.
//! - Uma cena pode entrar sozinha numa saída quando algo é projetado e outra quando ele sai
//!   ([`Rule`]; ex.: "Pastor + projeção" com a Bíblia no ar e "Pastor" depois).
//! - Tudo isso só vale com "Usar cenas" ligado ([`SceneSet::on`]).

use serde::{Deserialize, Serialize};

/// Limite de cenas e camadas (proteção contra dados absurdos).
const MAX_SCENES: usize = 40;
const MAX_LAYERS: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LayerKind {
    /// A entrada `source` (id da câmera); sem ela, ainda falta escolher.
    Camera {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
        /// Vaga de câmera (até a 0.3.0): só se lê, para virar `source` ([`SceneSet::sane`]).
        #[serde(default, skip_serializing)]
        slot: u8,
    },
    /// O que o telão mostra (letra, Bíblia, mídia).
    Projection,
    /// Faixa com a letra/versículo no ar (lower third).
    Caption,
    /// Nome de quem fala ("Pr. João Silva").
    Name,
    /// Logo da igreja.
    Logo,
    /// Fundo escuro em degradê.
    Background,
    /// Foto (uma imagem da Mídia), em geral atrás de tudo no lugar do fundo escuro. Caber ou
    /// preencher e espelhar são os da camada (`fit`, `mirror`).
    Photo {
        /// Nome do arquivo na pasta da mídia.
        file: String,
        /// Ampliação em % (100 = só o que o enquadramento pede).
        #[serde(default = "photo_zoom")]
        zoom: u16,
        /// Que parte aparece, como o `object-position` do CSS: 0 = esquerda/cima, 100 = direita/baixo.
        #[serde(default = "middle")]
        pan_x: f32,
        #[serde(default = "middle")]
        pan_y: f32,
        /// Quartos de volta no sentido horário (0 a 3).
        #[serde(default)]
        turn: u8,
        /// Quanto escurece, em % (o que está por cima lê melhor).
        #[serde(default)]
        dark: u8,
    },
}

fn photo_zoom() -> u16 {
    100
}
fn middle() -> f32 {
    50.0
}

/// Onde a foto `iw`×`ih` (já girada) fica dentro da caixa `b` (x, y, w, h). `cover` preenche a
/// caixa; senão a foto cabe inteira. Igual ao `photoRect` de `scenes.ts`.
pub fn photo_rect(b: [f32; 4], iw: f32, ih: f32, cover: bool, zoom: u16, pan: (f32, f32)) -> [f32; 4] {
    let (kx, ky) = (b[2] / iw.max(1.0), b[3] / ih.max(1.0));
    let k = if cover { kx.max(ky) } else { kx.min(ky) } * zoom as f32 / 100.0;
    let (w, h) = (iw.max(1.0) * k, ih.max(1.0) * k);
    [b[0] + (b[2] - w) * pan.0 / 100.0, b[1] + (b[3] - h) * pan.1 / 100.0, w, h]
}

/// Como a imagem ocupa a camada.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    /// Preenche e corta o que sobra.
    #[default]
    Fill,
    /// Cabe inteira (sobra faixa).
    Fit,
    /// Tamanho original, centralizada (corta as bordas).
    Crop,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    #[default]
    None,
    Soft,
    Strong,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Enter {
    #[default]
    None,
    Fade,
    SlideLeft,
    SlideUp,
}

/// Corte da fonte, como no OBS (Alt + arrastar a borda): quanto some de cada
/// lado, em % da fonte (0–100). A caixa da camada (`x`, `y`, `w`, `h`) é a
/// parte que aparece; o conteúdo não muda de escala ao cortar.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Crop {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Crop {
    pub fn is_zero(&self) -> bool {
        *self == Crop::default()
    }
}

/// Uma camada da cena. Posição e tamanho em % do quadro (0–100).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    #[serde(flatten)]
    pub kind: LayerKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub fit: Fit,
    /// Cantos arredondados (px num quadro de 1920×1080).
    #[serde(default)]
    pub radius: u16,
    #[serde(default)]
    pub border: Strength,
    #[serde(default)]
    pub shadow: Strength,
    /// Espelha a câmera (como um espelho).
    #[serde(default)]
    pub mirror: bool,
    #[serde(default)]
    pub enter: Enter,
    #[serde(default = "enter_ms")]
    pub enter_ms: u32,
    /// Corte da fonte (cenas antigas: sem corte).
    #[serde(default, skip_serializing_if = "Crop::is_zero")]
    pub crop: Crop,
}

fn yes() -> bool {
    true
}
fn enter_ms() -> u32 {
    400
}

/// O que, ao ser projetado, troca a cena sozinho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Bible,
    Song,
    Video,
    /// Tela preta (F4).
    Black,
    /// Foto.
    Image,
    Presentation,
    /// Contagem, quiz ou sorteio.
    Interactive,
}

/// O que acontece com a cena quando o conteúdo sai do ar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Leave {
    /// Fica a cena que está.
    #[default]
    Stay,
    /// Volta a de antes de a automação entrar.
    Back,
    Scene { id: String },
}

/// Regra da aba Automações: a cena de um tipo de conteúdo numa saída.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub on: Trigger,
    /// Saída que muda.
    pub output: String,
    /// Cena que entra (`None` = não muda ao entrar).
    #[serde(default)]
    pub enter: Option<String>,
    #[serde(default)]
    pub leave: Leave,
}

/// A automação que está valendo numa saída.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// Cena que ela pôs no ar. Se o ar mostra outra, alguém trocou à mão.
    pub scene: String,
    /// Cena de antes dela.
    pub base: String,
}

/// Automação como era até a 0.2.5: guardada na cena, só para entrar. Vira [`Rule`] ao abrir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auto {
    pub on: Trigger,
    /// Saída que muda.
    pub output: String,
}

/// O que acontece com a música enquanto a cena está no ar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneSound {
    #[default]
    Keep,
    /// Abaixa a música (para alguém falar por cima).
    Duck,
    Mute,
}

impl SceneSound {
    /// Quanto sobra do volume da música, de 0 a 1.
    pub fn music(self) -> f32 {
        match self {
            SceneSound::Keep => 1.0,
            SceneSound::Duck => 0.45,
            SceneSound::Mute => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneDef {
    pub id: String,
    pub name: String,
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub auto: Vec<Auto>,
    /// Veio dos modelos do Lumen (dá para restaurar).
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub sound: SceneSound,
    /// Os sons marcados para sair com a cena no telão ("video", "music", "quiz", "web:<página>",
    /// "pc:<programa>"). Vazio: o som fica como está. `None` só vem de um app antigo, que não
    /// conhece o campo: ao salvar, ficam os que havia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<Vec<String>>,
}

/// Configuração das cenas (fica salva).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneSet {
    /// "Usar cenas". Desligado, os telões mostram só o que é projetado. Numa instalação nova vem
    /// desligado; quem já tinha cenas guardadas continua com elas.
    #[serde(default = "yes")]
    pub on: bool,
    pub scenes: Vec<SceneDef>,
    /// Automações: no máximo uma por conteúdo em cada saída.
    pub rules: Vec<Rule>,
    /// Vagas de câmera (até a 0.3.0): só se leem, para as cenas guardadas virarem entradas.
    #[serde(skip_serializing)]
    pub slots: Vec<Option<String>>,
    /// Nome mostrado pela camada "nome do pregador".
    pub speaker: String,
}

impl Default for SceneSet {
    fn default() -> Self {
        Self { on: false, scenes: templates(), rules: vec![], slots: vec![], speaker: String::new() }
    }
}

/// Prévia e ar de uma saída.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bus {
    pub output: String,
    pub program: String,
    pub preview: String,
    /// Duração da transição (0 = corte seco).
    pub transition_ms: u32,
    /// Duração usada na última troca do ar (as telas animam com ela).
    #[serde(default)]
    pub last_ms: u32,
    /// Automação valendo agora.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Held>,
}

fn layer(id: &str, kind: LayerKind, x: f32, y: f32, w: f32, h: f32) -> Layer {
    Layer {
        id: id.into(),
        kind,
        x,
        y,
        w,
        h,
        visible: true,
        fit: Fit::Fill,
        radius: 0,
        border: Strength::None,
        shadow: Strength::None,
        mirror: false,
        enter: Enter::None,
        enter_ms: 400,
        crop: Crop::default(),
    }
}

/// Faixa com o nome do pregador (canto inferior esquerdo).
fn name_tag(x: f32, y: f32) -> Layer {
    let mut l = layer("nome", LayerKind::Name, x, y, 34.0, 9.0);
    l.enter = Enter::SlideLeft;
    l
}

fn rounded(mut l: Layer, radius: u16, shadow: Strength) -> Layer {
    l.radius = radius;
    l.shadow = shadow;
    l
}

/// Modelos que já vêm no Lumen.
pub fn templates() -> Vec<SceneDef> {
    let cam = || LayerKind::Camera { source: None, slot: 0 };
    let def = |id: &str, name: &str, layers: Vec<Layer>| SceneDef {
        id: id.into(),
        name: name.into(),
        layers,
        auto: vec![],
        template: Some(id.into()),
        sound: SceneSound::Keep,
        audio: None,
    };
    vec![
        def("projecao", "Só projeção", vec![layer("projecao", LayerKind::Projection, 0.0, 0.0, 100.0, 100.0)]),
        def(
            "pastor-projecao",
            "Pastor + projeção",
            vec![
                layer("fundo", LayerKind::Background, 0.0, 0.0, 100.0, 100.0),
                rounded(layer("camera", cam(), 2.0, 26.5, 47.0, 47.0), 16, Strength::Soft),
                rounded(layer("projecao", LayerKind::Projection, 51.0, 26.5, 47.0, 47.0), 16, Strength::Soft),
                name_tag(3.5, 62.0),
            ],
        ),
        def(
            "pastor",
            "Pastor",
            vec![layer("camera", cam(), 0.0, 0.0, 100.0, 100.0), name_tag(4.0, 80.0)],
        ),
        def("camera-2", "Câmera lá fora", vec![layer("camera", cam(), 0.0, 0.0, 100.0, 100.0)]),
        def(
            "projecao-canto",
            "Projeção + pastor no canto",
            vec![
                layer("projecao", LayerKind::Projection, 0.0, 0.0, 100.0, 100.0),
                rounded(layer("camera", cam(), 71.0, 69.0, 26.0, 26.0), 14, Strength::Strong),
            ],
        ),
        def(
            "louvor",
            "Louvor (celular)",
            vec![layer("camera", cam(), 0.0, 0.0, 100.0, 100.0), layer("legenda", LayerKind::Caption, 6.0, 76.0, 88.0, 17.0)],
        ),
        def("logo", "Logo / intervalo", vec![layer("logo", LayerKind::Logo, 0.0, 0.0, 100.0, 100.0)]),
    ]
}

impl SceneDef {
    pub fn photos(&self) -> impl Iterator<Item = &str> {
        self.layers.iter().filter_map(|l| match &l.kind {
            LayerKind::Photo { file, .. } => Some(file.as_str()),
            _ => None,
        })
    }
}

impl SceneSet {
    pub fn get(&self, id: &str) -> Option<&SceneDef> {
        self.scenes.iter().find(|s| s.id == id)
    }

    pub fn first_id(&self) -> String {
        self.scenes.first().map(|s| s.id.clone()).unwrap_or_default()
    }

    /// Insere ou troca uma cena (validando). Devolve erro em texto.
    pub fn save(&mut self, mut scene: SceneDef) -> Result<(), String> {
        scene.name = scene.name.trim().chars().take(60).collect();
        if scene.id.trim().is_empty() {
            return Err("cena sem id".into());
        }
        if scene.name.is_empty() {
            return Err("dê um nome à cena".into());
        }
        if scene.layers.len() > MAX_LAYERS {
            return Err(format!("no máximo {MAX_LAYERS} camadas por cena"));
        }
        for l in &mut scene.layers {
            l.x = l.x.clamp(-50.0, 150.0);
            l.y = l.y.clamp(-50.0, 150.0);
            l.w = l.w.clamp(1.0, 200.0);
            l.h = l.h.clamp(1.0, 200.0);
            l.radius = l.radius.min(540);
            l.enter_ms = l.enter_ms.min(3000);
            if let LayerKind::Camera { source, .. } = &mut l.kind {
                if source.as_ref().is_some_and(|x| x.trim().is_empty() || x.len() > 200) {
                    *source = None;
                }
            }
            if let LayerKind::Photo { file, zoom, pan_x, pan_y, turn, dark } = &mut l.kind {
                // Só arquivo da pasta da mídia, nunca um caminho.
                if file.trim().is_empty() || file.len() > 255 || file.contains(['/', '\\']) || file.starts_with('.') {
                    return Err("a imagem da cena não é da Mídia".into());
                }
                *zoom = (*zoom).clamp(100, 400);
                *pan_x = pan_x.clamp(0.0, 100.0);
                *pan_y = pan_y.clamp(0.0, 100.0);
                *turn %= 4;
                *dark = (*dark).min(95);
            }
        }
        // Celular com o app antigo ainda manda as automações aqui.
        let old = std::mem::take(&mut scene.auto);
        let id = scene.id.clone();
        if scene.audio.is_none() {
            scene.audio = self.get(&id).and_then(|s| s.audio.clone());
        }
        if let Some(a) = &mut scene.audio {
            a.retain(|x| !x.is_empty() && x.len() <= 200);
            a.sort();
            a.dedup();
            a.truncate(32);
        }
        match self.scenes.iter().position(|s| s.id == scene.id) {
            Some(i) => self.scenes[i] = scene,
            None if self.scenes.len() >= MAX_SCENES => return Err(format!("no máximo {MAX_SCENES} cenas")),
            None => self.scenes.push(scene),
        }
        self.adopt(&id, old);
        Ok(())
    }

    /// Automações do jeito antigo viram regras (as que já existem ficam).
    fn adopt(&mut self, scene: &str, old: Vec<Auto>) {
        for a in old {
            if self.rule(a.on, &a.output).is_none() {
                self.rules.push(Rule { on: a.on, output: a.output, enter: Some(scene.to_string()), leave: Leave::Stay });
            }
        }
    }

    pub fn rule(&self, on: Trigger, output: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.on == on && r.output == output)
    }

    /// Guarda a regra no lugar da que havia; sem efeito nenhum, tira.
    pub fn set_rule(&mut self, rule: Rule) -> Result<(), String> {
        let named = rule.enter.iter().chain(match &rule.leave {
            Leave::Scene { id } => Some(id),
            _ => None,
        });
        for id in named {
            if self.get(id).is_none() {
                return Err("essa cena não existe mais".into());
            }
        }
        self.rules.retain(|r| !(r.on == rule.on && r.output == rule.output));
        if rule.enter.is_some() || matches!(rule.leave, Leave::Scene { .. }) {
            self.rules.push(rule);
        }
        Ok(())
    }

    /// Tira das regras as cenas que não existem mais.
    pub fn prune_rules(&mut self) {
        let mut rules = std::mem::take(&mut self.rules);
        for r in &mut rules {
            r.enter.take_if(|id| self.get(id).is_none());
            if matches!(&r.leave, Leave::Scene { id } if self.get(id).is_none()) {
                r.leave = Leave::Stay;
            }
        }
        rules.retain(|r| r.enter.is_some() || matches!(r.leave, Leave::Scene { .. }));
        self.rules = rules;
    }

    /// Volta uma cena de modelo ao original.
    pub fn restore(&mut self, id: &str) -> bool {
        let Some(cur) = self.scenes.iter_mut().find(|s| s.id == id) else { return false };
        let Some(t) = cur.template.clone().and_then(|t| templates().into_iter().find(|x| x.id == t)) else { return false };
        // As entradas escolhidas continuam, na ordem das camadas.
        let mut mine = cur.layers.iter().filter_map(|l| match &l.kind {
            LayerKind::Camera { source, .. } => Some(source.clone()),
            _ => None,
        });
        let mut layers = t.layers.clone();
        for l in &mut layers {
            if let LayerKind::Camera { source, .. } = &mut l.kind {
                *source = mine.next().flatten();
            }
        }
        *cur = SceneDef { id: cur.id.clone(), sound: cur.sound, audio: cur.audio.clone(), layers, ..t };
        true
    }

    /// O som da cena `program` (a primeira, antes de qualquer troca; `Keep` com as cenas desligadas).
    pub fn sound_of(&self, program: Option<&str>) -> SceneSound {
        let scene = match program {
            Some(id) => self.get(id),
            None => self.scenes.first(),
        };
        scene.filter(|_| self.on).map_or(SceneSound::Keep, |s| s.sound)
    }

    /// Os sons marcados na cena `program` (a primeira, antes de qualquer troca). `None`: nada
    /// marcado, ou cenas desligadas: o som fica como está.
    pub fn marked(&self, program: Option<&str>) -> Option<&[String]> {
        let scene = match program {
            Some(id) => self.get(id),
            None => self.scenes.first(),
        };
        scene.filter(|_| self.on)?.audio.as_deref().filter(|a| !a.is_empty())
    }

    /// Nenhuma cena tem entrada escolhida: `id` entra em todas as câmeras.
    pub fn first_input(&mut self, id: &str) {
        let layers = || self.scenes.iter().flat_map(|s| &s.layers);
        if layers().any(|l| self.camera_of(&l.kind).is_some()) {
            return;
        }
        for l in self.scenes.iter_mut().flat_map(|s| &mut s.layers) {
            if let LayerKind::Camera { source, .. } = &mut l.kind {
                *source = Some(id.to_string());
            }
        }
    }

    /// A entrada que uma camada mostra.
    pub fn camera_of<'a>(&'a self, kind: &'a LayerKind) -> Option<&'a str> {
        match kind {
            LayerKind::Camera { source, .. } => source.as_deref(),
            _ => None,
        }
    }

    /// Arquivos das fotos usadas nas cenas (para não apagar da Mídia sozinho).
    pub fn photos(&self) -> impl Iterator<Item = &str> {
        self.scenes.iter().flat_map(|s| s.photos())
    }

    /// Corrige dados antigos/estranhos ao carregar.
    pub fn sane(mut self) -> Self {
        if self.scenes.is_empty() {
            self.scenes = templates();
        }
        // Cenas guardadas com vagas: cada camada passa a mostrar a câmera que a vaga tinha.
        let slots = std::mem::take(&mut self.slots);
        for l in self.scenes.iter_mut().flat_map(|s| &mut s.layers) {
            if let LayerKind::Camera { source: source @ None, slot } = &mut l.kind {
                *source = slots.get(*slot as usize).cloned().flatten();
            }
        }
        for i in 0..self.scenes.len() {
            let (id, old) = (self.scenes[i].id.clone(), std::mem::take(&mut self.scenes[i].auto));
            self.adopt(&id, old);
        }
        self.prune_rules();
        self
    }
}

/// Câmeras que aparecem agora em alguma saída: a do nível 1 (se o telão
/// mostra a mídia) e as das cenas no ar das saídas `scene_outputs`. Uma página
/// do navegador só toca o som enquanto está aqui, como no OBS.
pub fn cameras_on_air(s: &crate::model::LiveState, scene_outputs: &[String]) -> Vec<String> {
    use crate::model::OutputMode;
    let mut out = Vec::new();
    if let Some(id) = &s.live_camera {
        if matches!(s.mode, OutputMode::Normal | OutputMode::Clear) {
            out.push(id.clone());
        }
    }
    for b in s.buses.iter().filter(|b| scene_outputs.contains(&b.output)) {
        let Some(sc) = s.scene_set.get(&b.program) else { continue };
        for l in sc.layers.iter().filter(|l| l.visible) {
            if let Some(id) = s.scene_set.camera_of(&l.kind) {
                if !out.iter().any(|x| x == id) {
                    out.push(id.to_string());
                }
            }
        }
    }
    out
}

impl crate::model::LiveState {
    /// Os sons marcados na cena que está no ar na saída `output` (ver [`SceneSet::marked`]).
    pub fn marked(&self, output: &str) -> Option<&[String]> {
        let program = self.buses.iter().find(|b| b.output == output).map(|b| b.program.as_str());
        self.scene_set.marked(program)
    }
}

/// O canal `channel` sai com esses sons marcados?
pub fn heard(marked: Option<&[String]>, channel: &str) -> bool {
    marked.is_none_or(|m| m.iter().any(|x| x == channel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_is_optional_and_only_saved_when_used() {
        // Cena salva antes do corte existir: abre sem corte.
        let old = r#"{"id":"cam","type":"camera","slot":0,"x":0,"y":0,"w":50,"h":50}"#;
        let l: Layer = serde_json::from_str(old).unwrap();
        assert!(l.crop.is_zero());
        assert!(!serde_json::to_string(&l).unwrap().contains("crop"), "sem corte, nem aparece no JSON");
        let cut = Layer { crop: Crop { left: 10.0, right: 5.5, ..Crop::default() }, ..l };
        let back: Layer = serde_json::from_str(&serde_json::to_string(&cut).unwrap()).unwrap();
        assert_eq!(back.crop, Crop { left: 10.0, top: 0.0, right: 5.5, bottom: 0.0 });
    }

    #[test]
    fn templates_are_valid_and_unique() {
        let t = templates();
        let mut ids: Vec<_> = t.iter().map(|s| s.id.as_str()).collect();
        ids.dedup();
        assert_eq!(ids.len(), t.len());
        let mut set = SceneSet::default();
        for s in t {
            set.save(s).unwrap();
        }
        assert_eq!(set.scenes.len(), templates().len(), "salvar o mesmo id troca, não duplica");
    }

    #[test]
    fn save_validates_and_restore_brings_back_the_template() {
        let mut set = SceneSet::default();
        let mut s = set.get("pastor").unwrap().clone();
        s.name = "  Pastor grande  ".into();
        s.layers[0].w = 9999.0;
        s.layers[0].kind = LayerKind::Camera { slot: 0, source: Some(" ".into()) };
        s.audio = Some(vec!["music".into(), "".into(), "music".into()]);
        s.auto.push(Auto { on: Trigger::Bible, output: "fora".into() });
        set.save(s).unwrap();
        let got = set.get("pastor").unwrap();
        assert_eq!(got.name, "Pastor grande");
        assert_eq!(got.layers[0].w, 200.0);
        assert_eq!(got.layers[0].kind, LayerKind::Camera { slot: 0, source: None });
        assert_eq!(got.audio.as_deref(), Some(&["music".to_string()][..]));
        let rule = Rule { on: Trigger::Bible, output: "fora".into(), enter: Some("pastor".into()), leave: Leave::Stay };
        assert_eq!(set.rules, vec![rule], "automação do app antigo vira regra");

        assert!(set.restore("pastor"));
        let back = set.get("pastor").unwrap();
        assert_eq!(back.name, "Pastor");
        assert_eq!(set.rules.len(), 1, "restaurar mantém as automações");
        assert_eq!(back.audio.as_deref(), Some(&["music".to_string()][..]), "e os sons marcados");
        // Um app antigo salva sem o campo: ficam os que havia. Lista vazia limpa.
        let mut old = back.clone();
        old.audio = None;
        set.save(old.clone()).unwrap();
        assert!(set.get("pastor").unwrap().audio.is_some());
        old.audio = Some(vec![]);
        set.save(old).unwrap();
        set.on = true;
        assert_eq!(set.marked(Some("pastor")), None, "nada marcado: o som fica como está");

        let bad = SceneDef { id: "x".into(), name: " ".into(), layers: vec![], auto: vec![], template: None, sound: SceneSound::Keep, audio: None };
        assert!(set.save(bad).is_err());
    }

    #[test]
    fn layer_json_is_flat() {
        let l = layer("c", LayerKind::Camera { source: None, slot: 1 }, 0.0, 0.0, 50.0, 50.0);
        let j = serde_json::to_value(&l).unwrap();
        assert_eq!(j["type"], "camera");
        assert!(j.get("slot").is_none(), "a vaga antiga não é mais gravada");
        assert!(j.get("source").is_none(), "sem fonte fixa, nem aparece no JSON");
        let fixed: Layer = serde_json::from_value(serde_json::json!({"id":"c","type":"camera","source":"pc-tela-0","x":0,"y":0,"w":50,"h":50})).unwrap();
        assert_eq!(fixed.kind, LayerKind::Camera { slot: 0, source: Some("pc-tela-0".into()) });
        let back: Layer = serde_json::from_value(serde_json::json!({"id":"p","type":"projection","x":0,"y":0,"w":100,"h":100})).unwrap();
        assert!(back.visible && back.enter_ms == 400);
    }

    #[test]
    fn photo_layer_has_defaults_and_is_validated() {
        // O app do celular não manda os campos que estão no padrão.
        let l: Layer = serde_json::from_value(serde_json::json!({"id":"foto","type":"photo","file":"a.jpg","x":0,"y":0,"w":100,"h":100})).unwrap();
        assert_eq!(l.kind, LayerKind::Photo { file: "a.jpg".into(), zoom: 100, pan_x: 50.0, pan_y: 50.0, turn: 0, dark: 0 });
        let mut set = SceneSet::default();
        let scene = |kind| SceneDef { id: "s".into(), name: "S".into(), layers: vec![layer("foto", kind, 0.0, 0.0, 100.0, 100.0)], auto: vec![], template: None, sound: SceneSound::Keep, audio: None };
        set.save(scene(LayerKind::Photo { file: "a.jpg".into(), zoom: 9000, pan_x: -5.0, pan_y: 300.0, turn: 5, dark: 100 })).unwrap();
        assert_eq!(set.get("s").unwrap().layers[0].kind, LayerKind::Photo { file: "a.jpg".into(), zoom: 400, pan_x: 0.0, pan_y: 100.0, turn: 1, dark: 95 });
        assert_eq!(set.photos().collect::<Vec<_>>(), ["a.jpg"]);
        for bad in ["", "../lumen.db", "/etc/passwd", "c:\\x.jpg", "..", ".oculto"] {
            let kind = LayerKind::Photo { file: bad.into(), zoom: 100, pan_x: 50.0, pan_y: 50.0, turn: 0, dark: 0 };
            assert!(set.save(scene(kind)).is_err(), "{bad}");
        }
    }

    #[test]
    fn photo_fills_fits_zooms_and_pans() {
        let b = [100.0, 0.0, 200.0, 100.0];
        // Foto quadrada: preenche (sobra em cima e embaixo) ou cabe (sobra dos lados).
        assert_eq!(photo_rect(b, 50.0, 50.0, true, 100, (50.0, 50.0)), [100.0, -50.0, 200.0, 200.0]);
        assert_eq!(photo_rect(b, 50.0, 50.0, false, 100, (50.0, 50.0)), [150.0, 0.0, 100.0, 100.0]);
        // Ampliada 2× e encostada em cima, à esquerda.
        assert_eq!(photo_rect(b, 200.0, 100.0, true, 200, (0.0, 0.0)), [100.0, 0.0, 400.0, 200.0]);
        assert_eq!(photo_rect(b, 200.0, 100.0, true, 200, (100.0, 100.0)), [-100.0, -100.0, 400.0, 200.0]);
    }

    #[test]
    fn cameras_on_air_follow_the_scene_and_the_screen() {
        use crate::model::{LiveState, OutputMode};
        let mut s = LiveState::default();
        let mut web = layer("web", LayerKind::Camera { slot: 0, source: Some("pc-web-1".into()) }, 0.0, 0.0, 30.0, 30.0);
        let mut sc = s.scene_set.get("pastor").unwrap().clone();
        sc.layers[0].kind = LayerKind::Camera { source: Some("cel".into()), slot: 0 };
        sc.layers.push(web.clone());
        s.scene_set.save(sc).unwrap();
        s.buses.push(Bus { output: "fora".into(), program: "pastor".into(), preview: "logo".into(), transition_ms: 0, last_ms: 0, held: None });
        let outs = vec!["fora".to_string()];
        assert_eq!(cameras_on_air(&s, &outs), vec!["cel".to_string(), "pc-web-1".to_string()]);
        assert!(cameras_on_air(&s, &[]).is_empty(), "saída que não segue as cenas não conta");
        // Trocou a cena: a página saiu do ar.
        s.buses[0].program = "logo".into();
        assert!(cameras_on_air(&s, &outs).is_empty());
        // Camada escondida não conta.
        web.visible = false;
        let mut sc = s.scene_set.get("logo").unwrap().clone();
        sc.layers.push(web);
        s.scene_set.save(sc).unwrap();
        assert!(cameras_on_air(&s, &outs).is_empty());
        // Câmera no telão (nível 1), menos com o telão no logo ou no preto.
        s.live_camera = Some("pc-web-2".into());
        assert_eq!(cameras_on_air(&s, &outs), vec!["pc-web-2".to_string()]);
        s.mode = OutputMode::Logo;
        assert!(cameras_on_air(&s, &outs).is_empty());
    }

    #[test]
    fn the_first_input_fills_the_ready_scenes() {
        let mut set = SceneSet::default().sane();
        set.first_input("pc-dev-video0");
        set.first_input("cel");
        let got: Vec<_> = set.scenes.iter().flat_map(|s| &s.layers).filter_map(|l| set.camera_of(&l.kind)).collect();
        assert!(!got.is_empty() && got.iter().all(|c| *c == "pc-dev-video0"), "só a primeira");
    }

    #[test]
    fn saved_slots_become_inputs() {
        let old = r#"{"on":true,"slots":["pc-dev-video0",null,"pc-web-abc"],"scenes":[{"id":"a","name":"A","layers":[
            {"id":"1","type":"camera","slot":0,"x":0,"y":0,"w":50,"h":50},
            {"id":"2","type":"camera","slot":1,"x":0,"y":0,"w":50,"h":50},
            {"id":"3","type":"camera","slot":2,"x":0,"y":0,"w":50,"h":50},
            {"id":"4","type":"camera","slot":0,"source":"pc-tela-0","x":0,"y":0,"w":50,"h":50}]}]}"#;
        let set = serde_json::from_str::<SceneSet>(old).unwrap().sane();
        let got: Vec<_> = set.scenes[0].layers.iter().map(|l| set.camera_of(&l.kind)).collect();
        assert_eq!(got, [Some("pc-dev-video0"), None, Some("pc-web-abc"), Some("pc-tela-0")]);
        let j = serde_json::to_string(&set).unwrap();
        assert!(!j.contains("slot"), "gravado só com as entradas");
    }
}
