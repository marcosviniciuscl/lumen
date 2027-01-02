//! Controle da câmera do celular pelo computador. O celular conta como está (`{"status":…}`) e
//! recebe o que mudar (`{"control":…}`) pelo mesmo WebSocket da imagem, no Wi-Fi e no cabo.

use serde::{Deserialize, Serialize};

/// Uma das câmeras que o celular deixa usar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneLens {
    pub id: String,
    pub label: String,
}

/// O que o celular informa. Tudo opcional: cada aparelho tem as suas coisas.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneStatus {
    pub lenses: Vec<PhoneLens>,
    pub lens: String,
    pub zoom: f32,
    pub zoom_min: f32,
    pub zoom_max: f32,
    pub has_torch: bool,
    pub torch: bool,
    pub focus_locked: bool,
    pub exposure: i32,
    pub exposure_min: i32,
    pub exposure_max: i32,
    pub white: String,
    pub quality: String,
    /// Limite pedido de quadros por segundo (0 = o da qualidade).
    pub fps_limit: u32,
    /// Quadros por segundo que estão saindo.
    pub fps: u32,
    pub kbps: u32,
    pub weak: bool,
    pub battery: Option<u8>,
    pub charging: bool,
    /// Temperatura da bateria, em °C.
    pub temp: Option<f32>,
    /// Sinal do Wi-Fi, de 0 a 100.
    pub signal: Option<u8>,
    /// `cable`, `srt`, `webrtc` ou `direct`.
    pub path: String,
    pub paused: bool,
    /// Tela apagada ou escurecida.
    pub dark: bool,
    pub screen_locked: bool,
    /// Por que não bloqueou: `permission` (falta autorizar), `camera` (o aparelho corta) ou vazio.
    pub lock_problem: String,
    /// App preso na tela do celular.
    pub pinned: bool,
    /// "Não perturbar" ligado, ou esperando a autorização.
    pub quiet: bool,
    pub quiet_problem: bool,
}

impl PhoneStatus {
    /// Vem da rede: textos curtos e listas pequenas.
    pub(crate) fn trimmed(mut self) -> Self {
        let cut = |s: &mut String| *s = s.chars().take(40).collect();
        self.lenses.truncate(8);
        for l in &mut self.lenses {
            cut(&mut l.id);
            cut(&mut l.label);
        }
        for s in [&mut self.lens, &mut self.white, &mut self.quality, &mut self.path, &mut self.lock_problem] {
            cut(s);
        }
        self.battery = self.battery.map(|b| b.min(100));
        self.signal = self.signal.map(|b| b.min(100));
        self
    }
}

/// Uma ordem do computador: só o que vem preenchido muda.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneControl {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub torch: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus_lock: Option<bool>,
    /// Focar neste ponto da imagem (0 a 1, como aparece no computador).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposure: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub white: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps_limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    /// Junto de `dark`: bloquear a tela em vez de só escurecer (vem das configurações).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet: Option<bool>,
}

/// Um celular transmitindo e o que ele contou por último.
#[derive(Clone, Debug, Serialize)]
pub struct Phone {
    pub id: String,
    pub name: String,
    /// `None`: app antigo, que não aceita controle.
    pub status: Option<PhoneStatus>,
}

/// A mensagem do celular com a situação dele.
#[derive(Deserialize)]
pub(crate) struct Report {
    pub status: PhoneStatus,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_sends_only_what_changes() {
        let c = PhoneControl { zoom: Some(2.0), ..Default::default() };
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"zoom":2.0}"#);
    }

    #[test]
    fn status_from_the_network_is_trimmed() {
        let text = format!(r#"{{"status":{{"lens":"{}","battery":250,"novo":1}}}}"#, "a".repeat(500));
        let s = serde_json::from_str::<Report>(&text).unwrap().status.trimmed();
        assert_eq!((s.lens.len(), s.battery), (40, Some(100)));
    }
}
