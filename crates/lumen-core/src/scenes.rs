//! Cenas: como as saídas que seguem as cenas (telão externo, transmissão,
//! retorno…) montam a imagem a partir de camadas (câmeras, projeção,
//! legenda, nome do pregador, logo).
//!
//! - As cenas usam **vagas** de câmera ("câmera principal", "câmera 2"…), não
//!   câmeras fixas: trocar a câmera de uma vaga muda todas as cenas que a usam.
//! - Cada saída tem a sua **prévia** e o seu **ar** (como numa mesa de corte):
//!   monta na prévia e manda ao ar com corte seco ou transição.
//! - Uma cena pode entrar sozinha numa saída quando algo é projetado
//!   (ex.: "Pregador + versículo" no telão externo ao projetar a Bíblia).

use serde::{Deserialize, Serialize};

/// Quantas vagas de câmera existem.
pub const SLOTS: usize = 3;
/// Limite de cenas e camadas (proteção contra dados absurdos).
const MAX_SCENES: usize = 40;
const MAX_LAYERS: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LayerKind {
    /// Câmera da vaga `slot` (0 = principal).
    Camera { slot: u8 },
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auto {
    pub on: Trigger,
    /// Saída que muda.
    pub output: String,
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
}

/// Configuração das cenas (fica salva).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneSet {
    pub scenes: Vec<SceneDef>,
    /// Câmera de cada vaga (id da câmera).
    pub slots: Vec<Option<String>>,
    /// Nome mostrado pela camada "nome do pregador".
    pub speaker: String,
}

impl Default for SceneSet {
    fn default() -> Self {
        Self { scenes: templates(), slots: vec![None; SLOTS], speaker: String::new() }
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
    let cam = |slot| LayerKind::Camera { slot };
    let def = |id: &str, name: &str, layers: Vec<Layer>| SceneDef {
        id: id.into(),
        name: name.into(),
        layers,
        auto: vec![],
        template: Some(id.into()),
    };
    vec![
        def("projecao", "Só projeção", vec![layer("projecao", LayerKind::Projection, 0.0, 0.0, 100.0, 100.0)]),
        def(
            "pastor-projecao",
            "Pastor + projeção",
            vec![
                layer("fundo", LayerKind::Background, 0.0, 0.0, 100.0, 100.0),
                rounded(layer("camera", cam(0), 2.0, 26.5, 47.0, 47.0), 16, Strength::Soft),
                rounded(layer("projecao", LayerKind::Projection, 51.0, 26.5, 47.0, 47.0), 16, Strength::Soft),
                name_tag(3.5, 62.0),
            ],
        ),
        def(
            "pastor",
            "Pastor",
            vec![layer("camera", cam(0), 0.0, 0.0, 100.0, 100.0), name_tag(4.0, 80.0)],
        ),
        def("camera-2", "Câmera lá fora", vec![layer("camera", cam(1), 0.0, 0.0, 100.0, 100.0)]),
        def(
            "projecao-canto",
            "Projeção + pastor no canto",
            vec![
                layer("projecao", LayerKind::Projection, 0.0, 0.0, 100.0, 100.0),
                rounded(layer("camera", cam(0), 71.0, 69.0, 26.0, 26.0), 14, Strength::Strong),
            ],
        ),
        def(
            "louvor",
            "Louvor (celular)",
            vec![layer("camera", cam(2), 0.0, 0.0, 100.0, 100.0), layer("legenda", LayerKind::Caption, 6.0, 76.0, 88.0, 17.0)],
        ),
        def("logo", "Logo / intervalo", vec![layer("logo", LayerKind::Logo, 0.0, 0.0, 100.0, 100.0)]),
    ]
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
            if let LayerKind::Camera { slot } = &mut l.kind {
                *slot = (*slot).min(SLOTS as u8 - 1);
            }
        }
        scene.auto.dedup();
        match self.scenes.iter().position(|s| s.id == scene.id) {
            Some(i) => self.scenes[i] = scene,
            None if self.scenes.len() >= MAX_SCENES => return Err(format!("no máximo {MAX_SCENES} cenas")),
            None => self.scenes.push(scene),
        }
        Ok(())
    }

    /// Cena que entra sozinha numa saída quando `trigger` acontece.
    pub fn auto_for(&self, trigger: Trigger) -> Vec<(String, String)> {
        self.scenes
            .iter()
            .flat_map(|s| s.auto.iter().filter(move |a| a.on == trigger).map(move |a| (a.output.clone(), s.id.clone())))
            .collect()
    }

    /// Volta uma cena de modelo ao original.
    pub fn restore(&mut self, id: &str) -> bool {
        let Some(cur) = self.scenes.iter_mut().find(|s| s.id == id) else { return false };
        let Some(t) = cur.template.clone().and_then(|t| templates().into_iter().find(|x| x.id == t)) else { return false };
        let auto = std::mem::take(&mut cur.auto);
        *cur = SceneDef { id: cur.id.clone(), auto, ..t };
        true
    }

    /// Corrige dados antigos/estranhos ao carregar.
    pub fn sane(mut self) -> Self {
        self.slots.resize(SLOTS, None);
        if self.scenes.is_empty() {
            self.scenes = templates();
        }
        self
    }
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
        s.layers[0].kind = LayerKind::Camera { slot: 9 };
        s.auto.push(Auto { on: Trigger::Bible, output: "fora".into() });
        set.save(s).unwrap();
        let got = set.get("pastor").unwrap();
        assert_eq!(got.name, "Pastor grande");
        assert_eq!(got.layers[0].w, 200.0);
        assert_eq!(got.layers[0].kind, LayerKind::Camera { slot: 2 });
        assert_eq!(set.auto_for(Trigger::Bible), vec![("fora".to_string(), "pastor".to_string())]);

        assert!(set.restore("pastor"));
        let back = set.get("pastor").unwrap();
        assert_eq!(back.name, "Pastor");
        assert_eq!(back.auto.len(), 1, "restaurar mantém as automações");

        let bad = SceneDef { id: "x".into(), name: " ".into(), layers: vec![], auto: vec![], template: None };
        assert!(set.save(bad).is_err());
    }

    #[test]
    fn layer_json_is_flat() {
        let l = layer("c", LayerKind::Camera { slot: 1 }, 0.0, 0.0, 50.0, 50.0);
        let j = serde_json::to_value(&l).unwrap();
        assert_eq!(j["type"], "camera");
        assert_eq!(j["slot"], 1);
        let back: Layer = serde_json::from_value(serde_json::json!({"id":"p","type":"projection","x":0,"y":0,"w":100,"h":100})).unwrap();
        assert!(back.visible && back.enter_ms == 400);
    }
}
