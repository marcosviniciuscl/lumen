//! Pareamento de celulares: só controla o telão quem digitou o código de
//! 4 dígitos mostrado no computador (Ajustes › Celular). Depois disso o
//! aparelho recebe um token e não precisa digitar de novo.
//!
//! Telas pela rede (TV, navegador) só assistem: não precisam de código.

use serde::{Deserialize, Serialize};

use crate::{Db, Result};

const KEY: &str = "pairing";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// Segredo do aparelho (nunca aparece na tela do operador inteiro).
    pub token: String,
    pub name: String,
    pub paired_ms: u64,
    pub last_ms: u64,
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

pub fn new_pin() -> String {
    format!("{:04}", random_u128() % 10_000)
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
        });
        Some(token)
    }

    pub fn valid(&self, token: Option<&str>) -> bool {
        !self.require || token.is_some_and(|t| self.devices.iter().any(|d| d.token == t))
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
}
