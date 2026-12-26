//! Barra de status do operador (`StatusBar.svelte`): o retrato do que importa agora (telões,
//! celulares, transmissão, processador, bateria), pedido pela interface a cada 3 s.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::screens::{SysState, SystemStats};
use crate::AppState;

/// Celulares conectados agora (nome e função → conexões abertas). Vem dos avisos do servidor
/// (`NetEvent::DeviceIn`/`DeviceOut`).
static PHONES: LazyLock<Mutex<HashMap<(String, String), usize>>> = LazyLock::new(Default::default);

pub fn phone_in(name: &str, role: &str) {
    if let Ok(mut m) = PHONES.lock() {
        *m.entry((name.to_string(), role.to_string())).or_default() += 1;
    }
}

pub fn phone_out(name: &str, role: &str) {
    if let Ok(mut m) = PHONES.lock() {
        let key = (name.to_string(), role.to_string());
        if let Some(n) = m.get_mut(&key) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                m.remove(&key);
            }
        }
    }
}

#[derive(Serialize)]
pub struct Phone {
    name: String,
    role: String,
}

#[derive(Serialize)]
pub struct Screen {
    id: String,
    name: String,
    /// Tela pela rede (TV, outro computador, celular): `connected` diz quantos aparelhos.
    network: bool,
    open: bool,
    /// Esperando o monitor dela voltar (projetor desligado ou desconectado).
    waiting: bool,
    connected: usize,
}

#[derive(Serialize)]
pub struct StatusInfo {
    system: SystemStats,
    screens: Vec<Screen>,
    phones: Vec<Phone>,
    /// Endereço para os celulares (`None` = controle pelo celular desligado).
    base_url: Option<String>,
    /// Transmitindo desde (ms); `None` = não está transmitindo.
    stream_since_ms: Option<u64>,
}

#[tauri::command]
pub fn status_info(app: AppHandle, sys: State<SysState>) -> StatusInfo {
    let st = app.state::<AppState>();
    let (port, connected) = match st.server.lock().ok().as_deref().and_then(|s| s.as_ref()).filter(|h| !h.addr.ip().is_loopback()) {
        Some(h) => (Some(h.addr.port()), h.connected()),
        None => (None, HashMap::new()),
    };
    let open = crate::screens::open_screens(app.clone());
    let waiting = crate::monitors::waiting();
    let screens = crate::screens::outputs(&st)
        .into_iter()
        .map(|o| Screen {
            open: open.contains(&o.id),
            waiting: waiting.contains(&o.id),
            connected: connected.get(&o.id).copied().unwrap_or(0),
            network: o.network,
            name: o.name,
            id: o.id,
        })
        .collect();
    let mut phones: Vec<Phone> = PHONES
        .lock()
        .map(|m| m.keys().map(|(name, role)| Phone { name: name.clone(), role: role.clone() }).collect())
        .unwrap_or_default();
    phones.sort_by(|a, b| a.name.cmp(&b.name));
    StatusInfo {
        system: crate::screens::stats(&app, &sys),
        screens,
        phones,
        base_url: port.and_then(|p| crate::local_ip().map(|ip| format!("http://{ip}:{p}"))),
        stream_since_ms: crate::stream::since(&app),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_come_and_go() {
        phone_in("Galaxy do Pedro", "Operador");
        phone_in("Galaxy do Pedro", "Operador");
        phone_out("Galaxy do Pedro", "Operador");
        assert!(PHONES.lock().unwrap().contains_key(&("Galaxy do Pedro".into(), "Operador".into())), "uma conexão ainda aberta");
        phone_out("Galaxy do Pedro", "Operador");
        phone_out("Galaxy do Pedro", "Operador");
        assert!(!PHONES.lock().unwrap().contains_key(&("Galaxy do Pedro".into(), "Operador".into())));
    }
}
