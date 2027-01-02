//! Pareamento de celulares: só controla o telão quem digitou o código de
//! 4 dígitos mostrado no computador (Configurações › Controle remoto). Depois disso o
//! aparelho recebe um token e não precisa digitar de novo.
//!
//! Telas pela rede (TV, navegador) só assistem: não precisam de código.

use serde::{Deserialize, Serialize};

use crate::engine::Command;
use crate::model::{ItemKind, LiveState};
use crate::{Db, Result};

const KEY: &str = "pairing";
const ID_KEY: &str = "server_id";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// Segredo do aparelho (nunca aparece na tela do operador inteiro).
    pub token: String,
    pub name: String,
    pub paired_ms: u64,
    pub last_ms: u64,
    /// Função própria (`None` = a função padrão de Controle remoto).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
}

/// Identificação fixa deste Lumen, criada na primeira vez. O app guarda a autorização por ela:
/// em outra rede (outro IP) o computador continua sendo o mesmo e não pede o código de novo.
pub fn server_id(db: &Db) -> Result<String> {
    if let Some(id) = db.setting(ID_KEY)?.filter(|id| !id.is_empty()) {
        return Ok(id);
    }
    let id = format!("{:032x}", random_u128());
    db.set_setting(ID_KEY, &id)?;
    Ok(id)
}

/// O que um aparelho pode fazer (Controle remoto › Aparelhos e funções).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Tudo, inclusive tirar do telão a mídia de qualquer um.
    Admin,
    /// Projetar, enviar e controlar mídia.
    #[default]
    Operator,
    /// Ver letra e cifra e passar os slides da música.
    Musician,
    /// Ver o retorno, a Bíblia e o cronômetro.
    Preacher,
    /// Só mostra o telão.
    Display,
    /// Só filma: o app abre direto na câmera e não mostra mais nada (celular emprestado).
    Camera,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pairing {
    pub pin: String,
    /// Desligado: qualquer aparelho na rede controla (rede só da igreja).
    pub require: bool,
    pub devices: Vec<Device>,
}

impl Default for Pairing {
    fn default() -> Self {
        Self { pin: String::new(), require: true, devices: vec![] }
    }
}

fn random_u128() -> u128 {
    uuid::Uuid::new_v4().as_u128()
}

/// Senha de uso único (a transmissão SRT da câmera).
pub fn new_secret() -> String {
    format!("{:032x}", random_u128())
}

pub fn new_pin() -> String {
    format!("{:04}", random_u128() % 10_000)
}

impl Role {
    /// Este aparelho pode mandar este comando agora? (O computador pode tudo.)
    pub fn allows(self, cmd: &Command, st: &LiveState) -> bool {
        let kind = |item: &uuid::Uuid| st.service.items.iter().find(|i| i.id == *item).map(|i| i.kind);
        let live_kind = st.live.as_ref().and_then(|c| kind(&c.item));
        let preview_kind = st.preview.as_ref().and_then(|c| kind(&c.item));
        match self {
            Role::Admin => true,
            // Aprovar pedidos é do computador e do administrador.
            Role::Operator => !matches!(cmd, Command::ApprovePending { .. } | Command::RejectPending { .. }),
            // Passa os slides da música, e só da música.
            Role::Musician => match cmd {
                Command::Next | Command::Prev => live_kind == Some(ItemKind::Song),
                Command::GoLive { item, .. } | Command::Preview { item, .. } => kind(item) == Some(ItemKind::Song),
                Command::PreviewToLive => preview_kind == Some(ItemKind::Song),
                _ => false,
            },
            // O cronômetro da pregação.
            Role::Preacher => matches!(cmd, Command::PreachStart | Command::PreachPause | Command::PreachReset | Command::SetPreachGoal { .. }),
            Role::Display | Role::Camera => false,
        }
    }

    /// Pode enviar e projetar fotos, vídeos e câmera.
    pub fn can_send_media(self) -> bool {
        matches!(self, Role::Admin | Role::Operator)
    }

    /// Pode mandar a imagem da câmera para o computador (quem a põe no telão é o operador).
    pub fn can_send_camera(self) -> bool {
        self == Role::Camera || self.can_send_media()
    }

    /// Pode consultar músicas, Bíblia e mídia, e virar uma tela.
    pub fn can_ask(self) -> bool {
        self != Role::Camera
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::Admin => "Administrador",
            Role::Operator => "Operador",
            Role::Musician => "Músico",
            Role::Preacher => "Pregador",
            Role::Display => "Só tela",
            Role::Camera => "Só câmera",
        }
    }
}

impl Pairing {
    /// Carrega; na primeira vez cria o código.
    pub fn load(db: &Db) -> Result<Self> {
        let mut p: Self = match db.setting(KEY)? {
            Some(json) => serde_json::from_str(&json).unwrap_or_default(),
            None => Self::default(),
        };
        if p.pin.len() != 4 {
            p.pin = new_pin();
            p.save(db)?;
        }
        Ok(p)
    }

    pub fn save(&self, db: &Db) -> Result<()> {
        db.set_setting(KEY, &serde_json::to_string(self)?)
    }

    /// Código certo: autoriza o aparelho e devolve o token dele.
    pub fn pair(&mut self, pin: &str, name: &str, now_ms: u64) -> Option<String> {
        if pin.trim() != self.pin {
            return None;
        }
        let token = format!("{:032x}", random_u128());
        let name = name.trim().chars().take(60).collect::<String>();
        self.devices.push(Device {
            token: token.clone(),
            name: if name.is_empty() { "Celular".into() } else { name },
            paired_ms: now_ms,
            last_ms: now_ms,
            role: None,
        });
        Some(token)
    }

    pub fn valid(&self, token: Option<&str>) -> bool {
        !self.require || token.is_some_and(|t| self.devices.iter().any(|d| d.token == t))
    }

    /// Aparelho pelo token.
    pub fn device(&self, token: Option<&str>) -> Option<&Device> {
        token.and_then(|t| self.devices.iter().find(|d| d.token == t))
    }

    /// Função do aparelho. Sem exigir código, quem não pareou fica com a padrão.
    pub fn role(&self, token: Option<&str>, default: Role) -> Role {
        self.device(token).and_then(|d| d.role).unwrap_or(default)
    }

    pub fn set_role(&mut self, token: &str, role: Option<Role>) -> bool {
        match self.devices.iter_mut().find(|d| d.token == token) {
            Some(d) => {
                d.role = role;
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, token: &str) {
        self.devices.retain(|d| d.token != token);
    }

    /// Marca que o aparelho apareceu (para mostrar "visto há pouco").
    pub fn touch(&mut self, token: &str, now_ms: u64) -> bool {
        match self.devices.iter_mut().find(|d| d.token == token) {
            Some(d) => {
                d.last_ms = now_ms;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_pairs_device_and_removal_revokes() {
        let db = Db::open_in_memory().unwrap();
        let mut p = Pairing::load(&db).unwrap();
        assert_eq!(p.pin.len(), 4);
        assert_eq!(Pairing::load(&db).unwrap().pin, p.pin, "o código não muda sozinho");
        assert!(!p.valid(None));

        let wrong = if p.pin == "0000" { "1111" } else { "0000" };
        assert!(p.pair(wrong, "x", 1).is_none());
        let token = p.pair(&format!(" {} ", p.pin), "Celular do João", 5).unwrap();
        assert!(p.valid(Some(&token)));
        assert!(!p.valid(Some("outro")));
        assert!(p.touch(&token, 9));
        p.save(&db).unwrap();

        let mut back = Pairing::load(&db).unwrap();
        assert_eq!(back.devices[0].name, "Celular do João");
        assert_eq!(back.devices[0].last_ms, 9);
        back.remove(&token);
        assert!(!back.valid(Some(&token)));

        back.require = false;
        assert!(back.valid(None), "sem exigir código, todo mundo controla");
    }

    #[test]
    fn roles_limit_commands() {
        use crate::engine::Engine;
        let e = Engine::new(Db::open_in_memory().unwrap());
        e.apply(Command::AddText { title: "Aviso".into(), text: "a".into() }).unwrap();
        let st = e.snapshot();
        let text_item = st.service.items[0].id;
        let mut st2 = st.clone();
        st2.service.items[0].kind = ItemKind::Song;

        assert!(Role::Operator.allows(&Command::Next, &st));
        assert!(!Role::Operator.allows(&Command::RejectPending { id: text_item }, &st));
        assert!(Role::Admin.allows(&Command::RejectPending { id: text_item }, &st));
        assert!(!Role::Display.allows(&Command::Next, &st));
        // Músico só mexe em música.
        let go = Command::GoLive { item: text_item, slide: 0 };
        assert!(!Role::Musician.allows(&go, &st));
        assert!(Role::Musician.allows(&go, &st2));
        assert!(!Role::Musician.allows(&Command::ClearLive, &st2));
        assert!(Role::Preacher.allows(&Command::PreachStart, &st));
        assert!(!Role::Preacher.allows(&Command::Next, &st));
        assert!(Role::Operator.can_send_media() && !Role::Musician.can_send_media());
        // Só câmera: manda a imagem e mais nada, nem a própria câmera para o telão.
        assert!(Role::Camera.can_send_camera() && !Role::Camera.can_send_media() && !Role::Camera.can_ask());
        assert!(Role::Operator.can_send_camera() && !Role::Musician.can_send_camera() && !Role::Display.can_send_camera());
        for cmd in [Command::Next, Command::ShowCamera { id: "c".into() }, Command::HideCamera, Command::ClearLive, Command::PreachStart] {
            assert!(!Role::Camera.allows(&cmd, &st2), "{cmd:?}");
        }
        assert_eq!(serde_json::to_string(&Role::Camera).unwrap(), "\"camera\"");

        let mut p = Pairing { pin: "1234".into(), ..Default::default() };
        let t = p.pair("1234", "Tablet", 1).unwrap();
        assert_eq!(p.role(Some(&t), Role::Operator), Role::Operator, "segue o padrão");
        assert!(p.set_role(&t, Some(Role::Musician)));
        assert_eq!(p.role(Some(&t), Role::Operator), Role::Musician);
        assert_eq!(p.role(None, Role::Display), Role::Display);
    }
}
