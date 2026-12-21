//! Examina a máquina para recomendar um perfil de desempenho.

use lumen_core::perf::{classify_gpu, GpuKind, HardwareInfo};

/// `webgl` é o nome da placa de vídeo que a interface (WebView) enxerga.
/// É a melhor pista de que o desenho está sendo feito por software.
pub fn detect(webgl: Option<String>) -> HardwareInfo {
    let mut sys = sysinfo::System::new_all();
    sys.refresh_memory();
    let ram_mb = sys.total_memory() / (1024 * 1024);
    let cpu = sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
    let threads = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);

    let webgl = webgl.unwrap_or_default();
    let from_webgl = if is_generic(&webgl) { GpuKind::Unknown } else { classify_gpu(&webgl) };
    let (from_system, system_name) = system_gpu();

    let mut driver_problem = false;
    let (gpu, gpu_name) = match (from_webgl, from_system) {
        // A placa existe, mas a interface está sem aceleração: driver com problema.
        (GpuKind::None, GpuKind::Integrated | GpuKind::Dedicated) => {
            driver_problem = true;
            (GpuKind::None, system_name)
        }
        // A interface já está sem aceleração: é isso que importa.
        (GpuKind::None, _) => (GpuKind::None, webgl.clone()),
        (GpuKind::Dedicated, _) => (GpuKind::Dedicated, webgl.clone()),
        (_, GpuKind::Unknown) => (from_webgl, webgl.clone()),
        (_, kind) => (kind, if is_generic(&webgl) || webgl.is_empty() { system_name } else { webgl.clone() }),
    };

    HardwareInfo { os: std::env::consts::OS.into(), cpu, threads, ram_mb, gpu, gpu_name, driver_problem }
}

/// Nomes que o navegador devolve quando esconde a placa de vídeo verdadeira.
/// O WebKitGTK (Linux) responde "Apple GPU" para qualquer placa, por privacidade.
fn is_generic(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    n.is_empty()
        || n == "webkit webgl"
        || n == "webkit"
        || n == "mozilla"
        || (n == "apple gpu" && !cfg!(target_os = "macos"))
}

/// Placa de vídeo vista pelo sistema operacional.
#[cfg(target_os = "linux")]
fn system_gpu() -> (GpuKind, String) {
    use std::fs;

    if !has_render_node() {
        return (GpuKind::None, "nenhuma placa de vídeo encontrada".into());
    }
    let pci_ids = ["/usr/share/misc/pci.ids", "/usr/share/hwdata/pci.ids", "/usr/share/pci.ids"]
        .iter()
        .find_map(|p| fs::read_to_string(p).ok())
        .unwrap_or_default();

    let mut found: Vec<(GpuKind, String)> = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/drm") else { return (GpuKind::Unknown, String::new()) };
    for e in entries.flatten() {
        let card = e.file_name().to_string_lossy().to_string();
        if !card.starts_with("card") || card.contains('-') {
            continue;
        }
        let read_hex = |f: &str| {
            let raw = fs::read_to_string(e.path().join("device").join(f)).unwrap_or_default();
            u16::from_str_radix(raw.trim().trim_start_matches("0x"), 16).ok()
        };
        let (Some(vendor), Some(device)) = (read_hex("vendor"), read_hex("device")) else { continue };
        let kind = match vendor {
            0x10de => GpuKind::Dedicated,
            0x1002 | 0x8086 => GpuKind::Integrated,
            // Máquinas virtuais (VirtualBox, VMware, QEMU): vídeo emulado.
            0x80ee | 0x15ad | 0x1af4 | 0x1234 => GpuKind::None,
            _ => continue,
        };
        let name = nvidia_model()
            .filter(|_| vendor == 0x10de)
            .or_else(|| pci_name(&pci_ids, vendor, device))
            .unwrap_or_else(|| vendor_name(vendor).to_string());
        if !found.iter().any(|(_, n)| *n == name) {
            found.push((kind, name));
        }
    }
    // A melhor placa primeiro; as outras aparecem entre parênteses
    // (notebooks costumam ter Intel + NVIDIA).
    found.sort_by_key(|(k, _)| std::cmp::Reverse(rank(*k)));
    match found.split_first() {
        None => (GpuKind::Unknown, String::new()),
        Some(((kind, name), [])) => (*kind, name.clone()),
        Some(((kind, name), rest)) => {
            let others: Vec<&str> = rest.iter().map(|(_, n)| n.as_str()).collect();
            (*kind, format!("{name} + {}", others.join(" + ")))
        }
    }
}

/// O driver proprietário da NVIDIA informa o modelo exato.
#[cfg(target_os = "linux")]
fn nvidia_model() -> Option<String> {
    let dir = std::fs::read_dir("/proc/driver/nvidia/gpus").ok()?;
    for gpu in dir.flatten() {
        let info = std::fs::read_to_string(gpu.path().join("information")).unwrap_or_default();
        if let Some(model) = info.lines().find_map(|l| l.strip_prefix("Model:")) {
            return Some(model.trim().to_string());
        }
    }
    None
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn vendor_name(vendor: u16) -> &'static str {
    match vendor {
        0x10de => "NVIDIA",
        0x1002 => "AMD",
        0x8086 => "Intel",
        _ => "vídeo de máquina virtual",
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
/// Procura o modelo no banco de dados de dispositivos PCI do sistema (pci.ids).
/// Ex.: "\t1c8d  GP107M [GeForce GTX 1050 Mobile]" vira "NVIDIA GeForce GTX 1050 Mobile".
fn pci_name(ids: &str, vendor: u16, device: u16) -> Option<String> {
    let vendor_tag = format!("{vendor:04x} ");
    let device_tag = format!("\t{device:04x} ");
    let mut lines = ids.lines().skip_while(|l| !l.starts_with(&vendor_tag));
    lines.next()?;
    let line = lines
        .take_while(|l| l.starts_with('\t') || l.starts_with('#') || l.is_empty())
        .find(|l| l.starts_with(&device_tag))?;
    let desc = line[device_tag.len()..].trim();
    // O nome comercial costuma estar entre colchetes.
    let model = match (desc.find('['), desc.rfind(']')) {
        (Some(a), Some(b)) if b > a => &desc[a + 1..b],
        _ => desc,
    };
    let brand = vendor_name(vendor);
    Some(if model.to_lowercase().starts_with(&brand.to_lowercase()) { model.to_string() } else { format!("{brand} {model}") })
}

/// No Windows pergunta ao DirectX (DXGI): ele lista as placas com nome,
/// fabricante e memória de vídeo própria, e marca o adaptador por software
/// ("Microsoft Basic Render Driver") de quem não tem driver de vídeo.
#[cfg(target_os = "windows")]
fn system_gpu() -> (GpuKind, String) {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};

    let mut best = (GpuKind::Unknown, String::new());
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return best };
    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..len]);
        let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || desc.VendorId == 0x1414;
        let vram_mb = desc.DedicatedVideoMemory / (1024 * 1024);
        let kind = if software {
            GpuKind::None
        } else if desc.VendorId == 0x10de || vram_mb >= 1024 {
            // NVIDIA, ou qualquer placa com 1 GB ou mais de memória própria.
            GpuKind::Dedicated
        } else {
            GpuKind::Integrated
        };
        if rank(kind) > rank(best.0) {
            best = (kind, name);
        }
    }
    best
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn system_gpu() -> (GpuKind, String) {
    (GpuKind::Unknown, String::new())
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn rank(k: GpuKind) -> u8 {
    match k {
        GpuKind::Unknown => 0,
        GpuKind::None => 1,
        GpuKind::Integrated => 2,
        GpuKind::Dedicated => 3,
    }
}

/// Existe algum dispositivo de desenho acelerado (/dev/dri/renderD*)?
#[cfg(target_os = "linux")]
pub fn has_render_node() -> bool {
    std::fs::read_dir("/dev/dri")
        .map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("renderD")))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: &str = "# comentário
8086  Intel Corporation
\t3e9b  CoffeeLake-H GT2 [UHD Graphics 630]
\t\t1028 0869  Dell
10de  NVIDIA Corporation
\t1c8c  GP107M [GeForce GTX 1050 Ti Mobile]
\t1c8d  GP107M [GeForce GTX 1050 Mobile]
\t1d01  GP108 [GeForce GT 1030]
10df  Emulex Corporation
\t1c8d  Outra coisa
";

    #[test]
    fn pci_names() {
        assert_eq!(pci_name(IDS, 0x10de, 0x1c8d).as_deref(), Some("NVIDIA GeForce GTX 1050 Mobile"));
        assert_eq!(pci_name(IDS, 0x8086, 0x3e9b).as_deref(), Some("Intel UHD Graphics 630"));
        assert_eq!(pci_name(IDS, 0x10de, 0xffff), None);
        assert_eq!(pci_name(IDS, 0x1002, 0x1c8d), None);
    }

    #[test]
    fn webkit_hides_gpu() {
        assert!(is_generic("Apple GPU") != cfg!(target_os = "macos"));
        assert!(!is_generic("NVIDIA GeForce GTX 1050"));
    }

    #[test]
    fn this_machine() {
        // Só mostra o que foi detectado (cargo test -- --nocapture).
        let hw = detect(Some("Apple GPU".into()));
        println!("{hw:?}");
        assert!(!hw.gpu_name.contains("Apple"));
    }
}
