//! Bateria do notebook (barra de status): quanto tem e se está na tomada. Computador sem
//! bateria = `None` (a barra não mostra).

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Battery {
    /// 0–100.
    pub pct: u8,
    /// Na tomada (carregando ou já cheia).
    pub plugged: bool,
}

#[cfg(target_os = "linux")]
pub fn read() -> Option<Battery> {
    read_from(std::path::Path::new("/sys/class/power_supply"))
}

/// Lê as fontes de energia do `/sys/class/power_supply` (uma pasta por fonte).
#[cfg(any(target_os = "linux", test))]
fn read_from(root: &std::path::Path) -> Option<Battery> {
    let text = |p: std::path::PathBuf| std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut pcts: Vec<u32> = Vec::new();
    let mut plugged = false;
    for e in std::fs::read_dir(root).ok()?.flatten() {
        let p = e.path();
        match text(p.join("type")).as_str() {
            "Battery" => {
                // Mouse e teclado sem fio também têm bateria (`scope` = Device): não contam.
                if text(p.join("scope")) == "Device" {
                    continue;
                }
                if let Ok(c) = text(p.join("capacity")).parse::<u32>() {
                    pcts.push(c.min(100));
                }
                // "Not charging": na tomada, mas parou de carregar (limite de carga).
                if matches!(text(p.join("status")).as_str(), "Charging" | "Full" | "Not charging") {
                    plugged = true;
                }
            }
            "Mains" | "USB" if text(p.join("online")) == "1" => plugged = true,
            _ => {}
        }
    }
    if pcts.is_empty() {
        return None;
    }
    let pct = pcts.iter().sum::<u32>() / pcts.len() as u32;
    Some(Battery { pct: pct as u8, plugged })
}

#[cfg(windows)]
pub fn read() -> Option<Battery> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: a função só escreve na estrutura passada.
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // BatteryFlag 128 = sem bateria, 255 = não sabe; BatteryLifePercent 255 = não sabe.
    if s.BatteryFlag & 128 != 0 || s.BatteryFlag == 255 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery { pct: s.BatteryLifePercent, plugged: s.ACLineStatus == 1 })
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn read() -> Option<Battery> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(root: &std::path::Path, name: &str, files: &[(&str, &str)]) {
        let d = root.join(name);
        std::fs::create_dir_all(&d).unwrap();
        for (f, v) in files {
            std::fs::write(d.join(f), format!("{v}\n")).unwrap();
        }
    }

    #[test]
    fn notebook_battery_and_charger() {
        let root = std::env::temp_dir().join(format!("lumen-bateria-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(read_from(&root), None, "computador de mesa: sem bateria");
        // Mouse sem fio não conta.
        supply(&root, "hidpp_battery_0", &[("type", "Battery"), ("scope", "Device"), ("capacity", "30"), ("status", "Discharging")]);
        assert_eq!(read_from(&root), None);
        supply(&root, "BAT0", &[("type", "Battery"), ("capacity", "84"), ("status", "Discharging")]);
        supply(&root, "AC", &[("type", "Mains"), ("online", "0")]);
        assert_eq!(read_from(&root), Some(Battery { pct: 84, plugged: false }));
        supply(&root, "AC", &[("type", "Mains"), ("online", "1")]);
        assert_eq!(read_from(&root), Some(Battery { pct: 84, plugged: true }));
        let _ = std::fs::remove_dir_all(&root);
    }
}
