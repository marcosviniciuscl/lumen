//! O som no Windows: o dos outros programas e o do navegador embutido nas saídas da tela de Som.
//!
//! Aqui não há saída muda como no Linux (`computer.rs`, `route.rs`): o Windows só tem as placas de
//! verdade. E calar um programa cala também quem o copia (o OBS tem o mesmo limite). Por isso:
//!
//! - o programa **muda de saída**: passa a tocar direto na saída mais alta das marcadas, no volume
//!   certo (o "Volume por aplicativo" das Configurações do Windows faz o mesmo);
//! - as outras saídas marcadas recebem uma **cópia** (`copy`, a captura por processo do Windows 10
//!   2004 em diante, a mesma do OBS);
//! - sem saída marcada, ou enquanto ainda toca na errada, fica mudo.
//!
//! **Volta ao normal:** o Windows guarda saída, volume e mudo por programa, mesmo reiniciando. O que
//! cada um tinha fica anotado num arquivo (`set_memory`) antes de mexer, e `mend` devolve: ao desligar
//! a chave, ao fechar o Lumen e, depois de uma queda, ao abrir de novo.
//!
//! **Limites:** um programa novo pode soar um instante na saída padrão até ser visto (`LOOK`), e o que
//! escolhe o aparelho por conta própria não muda de saída (fica mudo; troque nas opções dele).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::route::Leg;

/// Por onde um programa toca: a saída principal e as cópias.
#[derive(Debug, Default, PartialEq)]
struct Way {
    main: Option<(String, u8)>,
    /// Saída e quanto a cópia amplia o som (ela já vem com o volume da principal).
    copies: Vec<(String, f32)>,
}

/// O volume em % na curva da libmpv, como no resto do Lumen.
fn gain(volume: u8) -> f32 {
    (volume as f32 / 100.0).powi(3)
}

/// A principal é a mais alta: a cópia só diminui o som, nunca estoura. `None` numa saída = a padrão.
fn way(legs: &[Leg], default: Option<&str>) -> Way {
    let mut list: Vec<(String, u8)> = vec![];
    for (device, volume) in legs {
        let Some(d) = device.as_deref().or(default) else { continue };
        match list.iter_mut().find(|(x, _)| x == d) {
            Some((_, v)) => *v = (*v).max(*volume),
            None => list.push((d.to_string(), *volume)),
        }
    }
    let Some(top) = list.iter().map(|(_, v)| *v).max() else { return Way::default() };
    let at = list.iter().position(|(_, v)| *v == top).unwrap_or(0);
    let main = list.remove(at);
    let copies = list.into_iter().filter(|(_, v)| *v > 0).map(|(d, v)| (d, gain(v) / gain(top))).collect();
    Way { main: Some(main), copies }
}

/// Quem abriu quem: `pid` está debaixo de `root`?
fn under(parents: &HashMap<u32, u32>, pid: u32, root: u32) -> bool {
    let mut at = pid;
    // Os números se repetem com o tempo: um limite evita dar voltas.
    for _ in 0..32 {
        if at == root {
            return true;
        }
        match parents.get(&at) {
            Some(p) if *p != 0 && *p != at => at = *p,
            _ => return false,
        }
    }
    false
}

/// Como um programa estava antes de o Lumen mexer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Before {
    volume: f32,
    muted: bool,
    /// Saída escolhida no Windows ("" = a padrão), como o sistema a escreve.
    device: String,
}

/// Programa (caminho do .exe) → como estava.
type Memory = BTreeMap<String, Before>;

#[cfg(windows)]
pub use win::{default_device, mend, set_memory, stop, supported, BrowserRoute, ComputerSound};

#[cfg(windows)]
mod win {
    use super::*;

    use std::collections::btree_map::Entry;
    use std::collections::{BTreeSet, VecDeque};
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
    use std::sync::{mpsc, Arc, Mutex, OnceLock};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use windows::core::{implement, IInspectable, Interface, Ref, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, S_OK};
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::{
        eConsole, eMultimedia, eRender, ActivateAudioInterfaceAsync, AudioSessionStateActive, AudioSessionStateExpired,
        IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
        IAudioCaptureClient, IAudioClient, IAudioRenderClient, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
        AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS,
        AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, DEVICE_STATE_ACTIVE,
        PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
    };
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::System::WinRT::RoGetActivationFactory;

    use crate::computer::Program;
    use crate::sound::meter;

    /// De quanto em quanto olha os programas.
    const LOOK: Duration = Duration::from_millis(200);
    /// Como o Windows escreve um aparelho: a libmpv (e o Lumen) guarda só o fim.
    const ID: &str = "{0.0.0.00000000}.";
    /// O nome do executável do navegador embutido.
    const BROWSER: &str = "electron.exe";

    fn com() {
        // SAFETY: pode repetir; se a linha já tem outro modo, fica o dela.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    fn devices() -> Result<IMMDeviceEnumerator> {
        com();
        // SAFETY: chamada comum do COM, com ele já aberto.
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
    }

    /// Texto que o sistema aloca e nós soltamos.
    unsafe fn take(p: PWSTR) -> String {
        let s = unsafe { p.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(p.0 as *const c_void)) };
        s
    }

    fn short(d: &IMMDevice) -> Result<String> {
        // SAFETY: `GetId` devolve um texto alocado, que `take` solta.
        let id = unsafe { take(d.GetId()?) };
        Ok(id.strip_prefix(ID).unwrap_or(&id).to_string())
    }

    /// A saída padrão do Windows, como a libmpv a chama (sem o "wasapi/").
    pub fn default_device() -> Option<String> {
        let e = devices().ok()?;
        // SAFETY: o enumerador é válido.
        short(&unsafe { e.GetDefaultAudioEndpoint(eRender, eMultimedia) }.ok()?).ok()
    }

    // ------------------------------------------------------------ a saída de cada programa

    /// O que as Configurações do Windows usam em "Volume por aplicativo". Não é documentado (o
    /// EarTrumpet e o SoundSwitch usam igual); sem ele, `supported` diz que não dá.
    struct Policy(*mut c_void);

    impl Policy {
        const CLASS: &str = "Windows.Media.Internal.AudioPolicyConfig";
        /// Windows 11 e Windows 10 21H2 em diante; antes disso.
        const IIDS: [GUID; 2] = [GUID::from_u128(0xab3d4648_e242_459f_b02f_541c70306324), GUID::from_u128(0x2a59116d_6c4f_45e0_a74f_707e3fef9258)];
        /// Lugar das funções na interface: 6 do `IInspectable` e 19 que não usamos.
        const SET: usize = 25;
        const GET: usize = 26;

        fn open() -> Option<Self> {
            com();
            // SAFETY: pede a fábrica pelo nome; quem não tem devolve erro.
            let f: IInspectable = unsafe { RoGetActivationFactory(&HSTRING::from(Self::CLASS)) }.ok()?;
            Self::IIDS.iter().find_map(|iid| {
                let mut p = std::ptr::null_mut();
                // SAFETY: `query` só escreve em `p` se a interface existir, já com uma referência nossa.
                unsafe { f.query(iid, &mut p) }.is_ok().then_some(p).filter(|p| !p.is_null()).map(Self)
            })
        }

        unsafe fn method(&self, at: usize) -> *const c_void {
            unsafe { *(*(self.0 as *const *const *const c_void)).add(at) }
        }

        /// `device` vazio = a padrão do sistema.
        fn set(&self, pid: u32, device: &str) -> bool {
            type Set = unsafe extern "system" fn(*mut c_void, u32, i32, i32, *mut c_void) -> HRESULT;
            let id = HSTRING::from(device);
            [eMultimedia, eConsole].into_iter().all(|role| {
                // SAFETY: a posição e a assinatura são as da interface; o texto vive até a volta.
                unsafe {
                    let f: Set = std::mem::transmute(self.method(Self::SET));
                    f(self.0, pid, eRender.0, role.0, std::mem::transmute_copy(&id)).is_ok()
                }
            })
        }

        fn get(&self, pid: u32) -> String {
            type Get = unsafe extern "system" fn(*mut c_void, u32, i32, i32, *mut HSTRING) -> HRESULT;
            let mut id = HSTRING::new();
            // SAFETY: como em `set`; o texto devolvido passa a ser nosso.
            let ok = unsafe {
                let f: Get = std::mem::transmute(self.method(Self::GET));
                f(self.0, pid, eRender.0, eMultimedia.0, &mut id).is_ok()
            };
            if ok { id.to_string() } else { String::new() }
        }
    }

    impl Drop for Policy {
        fn drop(&mut self) {
            type Release = unsafe extern "system" fn(*mut c_void) -> u32;
            // SAFETY: a referência é nossa (`query`), e `Release` é a terceira função de toda interface.
            unsafe {
                let f: Release = std::mem::transmute(self.method(2));
                f(self.0);
            }
        }
    }

    /// Como as Configurações escrevem um aparelho.
    fn full(device: &str) -> String {
        format!(r"\\?\SWD#MMDEVAPI#{ID}{device}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}")
    }

    // ------------------------------------------------------------ quem está tocando

    /// O som de um programa numa saída.
    struct Session {
        pid: u32,
        device: String,
        active: bool,
        volume: ISimpleAudioVolume,
        meter: IAudioMeterInformation,
    }

    impl Session {
        fn all(e: &IMMDeviceEnumerator) -> Result<Vec<Self>> {
            let mut list = vec![];
            // SAFETY: chamadas comuns do COM; cada objeto se solta sozinho.
            unsafe {
                let found = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
                for i in 0..found.GetCount()? {
                    let d = found.Item(i)?;
                    // Um aparelho com defeito não esconde os outros.
                    let _ = Self::of(&d, &mut list);
                }
            }
            Ok(list)
        }

        unsafe fn of(d: &IMMDevice, list: &mut Vec<Self>) -> Result<()> {
            unsafe {
                let device = short(d)?;
                let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
                let s = m.GetSessionEnumerator()?;
                for i in 0..s.GetCount()? {
                    let c: IAudioSessionControl2 = s.GetSession(i)?.cast()?;
                    let state = c.GetState()?;
                    // Os sons do próprio Windows não são de um programa: não mudam de saída.
                    if state == AudioSessionStateExpired || c.IsSystemSoundsSession() == S_OK {
                        continue;
                    }
                    let Ok(pid) = c.GetProcessId() else { continue };
                    if pid != 0 {
                        list.push(Self { pid, device: device.clone(), active: state == AudioSessionStateActive, volume: c.cast()?, meter: c.cast()? });
                    }
                }
            }
            Ok(())
        }

        fn read(&self) -> (f32, bool) {
            // SAFETY: a interface é válida enquanto a sessão existir.
            unsafe { (self.volume.GetMasterVolume().unwrap_or(1.0), self.volume.GetMute().is_ok_and(|m| m.as_bool())) }
        }

        fn write(&self, volume: f32, muted: bool) {
            let (v, m) = self.read();
            // SAFETY: como em `read`.
            unsafe {
                // Volume antes de soltar o mudo, senão estoura um instante.
                if (v - volume).abs() > 0.001 {
                    let _ = self.volume.SetMasterVolume(volume, std::ptr::null());
                }
                if m != muted {
                    let _ = self.volume.SetMute(muted, std::ptr::null());
                }
            }
        }

        fn mute(&self) {
            let (v, _) = self.read();
            self.write(v, true);
        }

        fn peak(&self) -> f32 {
            // SAFETY: como em `read`.
            unsafe { self.meter.GetPeakValue() }.unwrap_or(0.0)
        }
    }

    /// Os processos do computador: quem abriu quem e o nome do executável.
    #[derive(Default)]
    struct Processes {
        parents: HashMap<u32, u32>,
        names: HashMap<u32, String>,
    }

    impl Processes {
        fn now() -> Self {
            let mut p = Self::default();
            // SAFETY: a lista é uma cópia do sistema, fechada no fim.
            unsafe {
                let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return p };
                let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
                let mut ok = Process32FirstW(list, &mut e).is_ok();
                while ok {
                    let end = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                    p.parents.insert(e.th32ProcessID, e.th32ParentProcessID);
                    p.names.insert(e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..end]).to_lowercase());
                    ok = Process32NextW(list, &mut e).is_ok();
                }
                let _ = CloseHandle(list);
            }
            p
        }

        fn own(&self, pid: u32) -> bool {
            under(&self.parents, pid, std::process::id())
        }

        fn browser(&self, pid: u32) -> bool {
            self.own(pid) && self.names.get(&pid).is_some_and(|n| n == BROWSER)
        }
    }

    fn exe_of(pid: u32) -> Option<String> {
        // SAFETY: só lê o caminho; o processo é fechado no fim.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
            let _ = CloseHandle(h);
            ok.ok()?;
            Some(String::from_utf16_lossy(&buf[..n as usize]))
        }
    }

    /// O nome que o programa dá a si mesmo ("Google Chrome"); sem ele, o do arquivo.
    fn label_of(exe: &str) -> String {
        described(exe).filter(|t| !t.is_empty()).unwrap_or_else(|| {
            let file = exe.rsplit('\\').next().unwrap_or(exe);
            file.strip_suffix(".exe").unwrap_or(file).to_string()
        })
    }

    fn described(exe: &str) -> Option<String> {
        let file = HSTRING::from(exe);
        // SAFETY: os ponteiros devolvidos apontam para dentro de `data`, que vive até o fim.
        unsafe {
            let size = GetFileVersionInfoSizeW(&file, None);
            let mut data = vec![0u8; (size > 0).then_some(size as usize)?];
            GetFileVersionInfoW(&file, None, size, data.as_mut_ptr().cast()).ok()?;
            let ask = |what: &str| -> Option<(*const u16, usize)> {
                let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
                VerQueryValueW(data.as_ptr().cast(), &HSTRING::from(what), &mut p, &mut n).as_bool().then_some((p as *const u16, n as usize)).filter(|(p, n)| !p.is_null() && *n > 0)
            };
            let (lang, _) = ask(r"\VarFileInfo\Translation").filter(|(_, n)| *n >= 4)?;
            let (a, b) = (lang.read_unaligned(), lang.add(1).read_unaligned());
            let (text, n) = ask(&format!(r"\StringFileInfo\{a:04x}{b:04x}\FileDescription"))?;
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
            Some(text.trim_matches(['\0', ' ']).to_string())
        }
    }

    // ------------------------------------------------------------ a cópia para outra saída

    const RATE: u32 = 48_000;

    fn format() -> WAVEFORMATEX {
        // 3 = números com vírgula; o sistema converte para o formato de cada aparelho.
        WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 }
    }

    /// Copia o som de um processo (e dos que ele abriu) para outra saída.
    struct Copy {
        pid: u32,
        device: String,
        gain: Arc<AtomicU32>,
        stop: Arc<AtomicBool>,
        thread: JoinHandle<()>,
    }

    impl Copy {
        fn open(pid: u32, device: &str, level: f32) -> Option<Self> {
            let (gain, stop) = (Arc::new(AtomicU32::new(level.to_bits())), Arc::new(AtomicBool::new(false)));
            let (d, g, s) = (device.to_string(), gain.clone(), stop.clone());
            let thread = std::thread::Builder::new()
                .name("copia-do-som".into())
                .spawn(move || {
                    if let Err(e) = copy(pid, &d, &g, &s) {
                        tracing::warn!("som do computador: a cópia para outra saída parou: {e}");
                        // Segura a vez: quem abre de novo é o `steer`, só quando esta linha acabar.
                        let t0 = Instant::now();
                        while t0.elapsed() < Duration::from_secs(10) && !s.load(Relaxed) && !STOP.load(Relaxed) {
                            std::thread::sleep(Duration::from_millis(200));
                        }
                    }
                })
                .ok()?;
            Some(Self { pid, device: device.to_string(), gain, stop, thread })
        }
    }

    impl Drop for Copy {
        fn drop(&mut self) {
            self.stop.store(true, Relaxed);
        }
    }

    #[implement(IActivateAudioInterfaceCompletionHandler)]
    struct Done(mpsc::Sender<()>);

    impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
        fn ActivateCompleted(&self, _: Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
            let _ = self.0.send(());
            Ok(())
        }
    }

    /// O PROPVARIANT do tipo BLOB, com o formato de 64 bits (o da biblioteca soltaria o nosso ponteiro).
    #[repr(C)]
    struct Blob {
        vt: u16,
        reserved: [u16; 3],
        size: u32,
        data: *mut c_void,
    }

    /// A captura do som de um processo (Windows 10 2004 em diante).
    fn listen(pid: u32) -> Result<IAudioClient> {
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };
        const VT_BLOB: u16 = 65;
        let blob = Blob { vt: VT_BLOB, reserved: [0; 3], size: size_of_val(&params) as u32, data: (&raw mut params).cast() };
        let (tx, rx) = mpsc::channel();
        let done: IActivateAudioInterfaceCompletionHandler = Done(tx).into();
        // SAFETY: `params` e `blob` vivem até a resposta; o sistema os lê na chamada.
        unsafe {
            let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some((&raw const blob).cast()), &done)?;
            if rx.recv_timeout(Duration::from_secs(5)).is_err() {
                return Err(E_FAIL.into());
            }
            let (mut code, mut client) = (E_FAIL, None);
            op.GetActivateResult(&mut code, &mut client)?;
            code.ok()?;
            client.ok_or(windows::core::Error::from(E_FAIL))?.cast()
        }
    }

    struct Event(HANDLE);

    impl Drop for Event {
        fn drop(&mut self) {
            // SAFETY: criado em `copy` e fechado só aqui.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    fn copy(pid: u32, device: &str, gain: &AtomicU32, stop: &AtomicBool) -> Result<()> {
        /// Amostras (dois canais) de um tempo em ms.
        const fn samples(ms: usize) -> usize {
            RATE as usize / 1000 * ms * 2
        }
        let fmt = format();
        // SAFETY: chamadas do WASAPI na ordem da documentação; os blocos são lidos e escritos só entre
        // `GetBuffer` e `ReleaseBuffer`, no tamanho que o sistema disse.
        unsafe {
            let ready = Event(CreateEventW(None, false, false, PCWSTR::null())?);
            let out: IAudioClient = devices()?.GetDevice(&HSTRING::from(format!("{ID}{device}")))?.Activate(CLSCTX_ALL, None)?;
            out.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 1_000_000, 0, &fmt, None)?;
            let (size, render) = (out.GetBufferSize()? as usize, out.GetService::<IAudioRenderClient>()?);

            let ear = listen(pid)?;
            ear.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK, 200_000, 0, &fmt, None)?;
            ear.SetEventHandle(ready.0)?;
            let capture: IAudioCaptureClient = ear.GetService()?;

            let mut queue: VecDeque<f32> = VecDeque::new();
            ear.Start()?;
            out.Start()?;
            while !stop.load(Relaxed) && !STOP.load(Relaxed) {
                WaitForSingleObject(ready.0, 20);
                let level = f32::from_bits(gain.load(Relaxed));
                while capture.GetNextPacketSize()? > 0 {
                    let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                    capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    let n = frames as usize * 2;
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        queue.extend(std::iter::repeat_n(0.0, n));
                    } else {
                        queue.extend(std::slice::from_raw_parts(data as *const f32, n).iter().map(|x| x * level));
                    }
                    capture.ReleaseBuffer(frames)?;
                }
                // Os relógios das duas placas andam diferente: atrasou demais, pula.
                if queue.len() > samples(120) {
                    queue.drain(..queue.len() - samples(40));
                }
                let waiting = out.GetCurrentPadding()? as usize;
                if waiting == 0 && !queue.is_empty() {
                    // Começo, ou ficou sem som: uma folga para não picotar.
                    (0..samples(20)).for_each(|_| queue.push_front(0.0));
                }
                let n = (size - waiting.min(size)).min(queue.len() / 2);
                if n > 0 {
                    let data = render.GetBuffer(n as u32)? as *mut f32;
                    for (i, x) in queue.drain(..n * 2).enumerate() {
                        data.add(i).write(x);
                    }
                    render.ReleaseBuffer(n as u32, 0)?;
                }
            }
            let _ = ear.Stop();
            let _ = out.Stop();
        }
        Ok(())
    }

    // ------------------------------------------------------------ como estava antes

    static MEMORY: OnceLock<PathBuf> = OnceLock::new();
    static MEMORY_LOCK: Mutex<()> = Mutex::new(());
    /// O Lumen está fechando: ninguém mexe mais no som dos programas.
    static STOP: AtomicBool = AtomicBool::new(false);

    /// Onde fica anotado como cada programa estava.
    pub fn set_memory(file: PathBuf) {
        let _ = MEMORY.set(file);
    }

    fn remembered() -> Memory {
        MEMORY.get().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn remember(m: &Memory) {
        let Some(f) = MEMORY.get() else { return };
        if m.is_empty() {
            let _ = std::fs::remove_file(f);
        } else if let Ok(b) = serde_json::to_vec_pretty(m) {
            if let Err(e) = std::fs::write(f, b) {
                tracing::warn!("som do computador: não deu para anotar como os programas estavam: {e}");
            }
        }
    }

    /// Devolve aos programas a saída, o volume e o mudo que tinham. `true`: falta algum, que não está
    /// aberto agora (chame de novo de tempos em tempos).
    pub fn mend() -> bool {
        let _guard = MEMORY_LOCK.lock();
        let mut m = remembered();
        if m.is_empty() {
            return false;
        }
        let Ok(list) = devices().and_then(|e| Session::all(&e)) else { return true };
        let policy = Policy::open();
        let mut done = BTreeSet::new();
        for s in &list {
            let Some(exe) = exe_of(s.pid).map(|e| e.to_lowercase()) else { continue };
            if let Some(b) = m.get(&exe) {
                if let Some(p) = &policy {
                    p.set(s.pid, &b.device);
                }
                s.write(b.volume, b.muted);
                done.insert(exe);
            }
        }
        m.retain(|exe, _| !done.contains(exe));
        remember(&m);
        !m.is_empty()
    }

    /// O Lumen vai fechar: para tudo e devolve o som aos programas.
    pub fn stop() {
        STOP.store(true, Relaxed);
        // A linha do som pode estar no meio de uma volta.
        std::thread::sleep(LOOK / 2);
        mend();
    }

    // ------------------------------------------------------------ pôr cada som no lugar

    /// Leva o som dos processos às saídas marcadas.
    struct Desk {
        devices: IMMDeviceEnumerator,
        policy: Policy,
        routed: HashMap<u32, String>,
        copies: Vec<Copy>,
    }

    impl Desk {
        fn open() -> Option<Self> {
            Some(Self { devices: devices().ok()?, policy: Policy::open()?, routed: HashMap::new(), copies: vec![] })
        }

        /// Põe um processo no lugar. `sessions`: os sons dele.
        fn steer(&mut self, pid: u32, sessions: &[&Session], way: &Way) {
            if let Some((device, volume)) = &way.main {
                if self.routed.get(&pid) != Some(device) && self.policy.set(pid, &full(device)) {
                    self.routed.insert(pid, device.clone());
                }
                for s in sessions {
                    if s.device == *device { s.write(gain(*volume), *volume == 0) } else { s.mute() }
                }
            } else {
                sessions.iter().for_each(|s| s.mute());
            }
            self.copies.retain(|c| c.pid != pid || (way.copies.iter().any(|(d, _)| *d == c.device) && !c.thread.is_finished()));
            for (device, level) in &way.copies {
                match self.copies.iter().find(|c| c.pid == pid && c.device == *device) {
                    Some(c) => c.gain.store(level.to_bits(), Relaxed),
                    None => self.copies.extend(Copy::open(pid, device, *level)),
                }
            }
        }

        /// Esquece os processos que fecharam.
        fn keep(&mut self, alive: &BTreeSet<u32>) {
            self.copies.retain(|c| alive.contains(&c.pid));
            self.routed.retain(|p, _| alive.contains(p));
        }
    }

    fn by_process(list: &[Session]) -> BTreeMap<u32, Vec<&Session>> {
        let mut m: BTreeMap<u32, Vec<&Session>> = BTreeMap::new();
        for s in list {
            m.entry(s.pid).or_default().push(s);
        }
        m
    }

    fn db(peak: f32) -> f32 {
        20.0 * peak.log10()
    }

    /// Dá para mudar a saída dos programas neste Windows?
    pub fn supported() -> bool {
        devices().is_ok() && Policy::open().is_some()
    }

    /// Um programa tocando (ou que já tocou e continua aberto).
    struct Known {
        label: String,
        exe: String,
        level: f32,
        at: Instant,
    }

    pub struct ComputerSound {
        desk: Desk,
        sessions: Vec<Session>,
        known: BTreeMap<u32, Known>,
        memory: Memory,
        outputs: Vec<String>,
        default: Option<String>,
        looked: Option<Instant>,
        taken: bool,
    }

    impl ComputerSound {
        pub fn open() -> Option<Self> {
            let memory = MEMORY_LOCK.lock().map(|_g| remembered()).unwrap_or_default();
            let mut s = Self {
                desk: Desk::open()?,
                sessions: vec![],
                known: BTreeMap::new(),
                memory,
                outputs: vec![],
                default: None,
                looked: None,
                taken: false,
            };
            s.look();
            Some(s)
        }

        pub fn alive(&mut self) -> bool {
            true
        }

        /// As saídas ligadas.
        pub fn outputs(&self) -> Vec<String> {
            self.outputs.clone()
        }

        /// A saída padrão do Windows (o Lumen não a troca).
        pub fn real_default(&self) -> Option<String> {
            self.default.clone()
        }

        /// A partir daqui os programas passam pelo Lumen.
        pub fn take(&mut self) {
            self.taken = true;
            self.looked = None;
        }

        fn look(&mut self) {
            self.looked = Some(Instant::now());
            // SAFETY: o enumerador é válido.
            self.outputs = unsafe { self.desk.devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }
                .and_then(|l| unsafe { (0..l.GetCount()?).map(|i| short(&l.Item(i)?)).collect() })
                .unwrap_or_default();
            self.default = default_device();
            let tree = Processes::now();
            self.sessions = Session::all(&self.desk.devices).unwrap_or_default();
            self.sessions.retain(|s| !tree.own(s.pid));
            let alive: BTreeSet<u32> = self.sessions.iter().map(|s| s.pid).collect();
            self.known.retain(|p, _| alive.contains(p));
            self.desk.keep(&alive);
        }

        pub fn apply(&mut self, legs: impl Fn(&str) -> Vec<Leg>) {
            if !self.taken || STOP.load(Relaxed) || self.looked.is_some_and(|t| t.elapsed() < LOOK) {
                return;
            }
            self.look();
            let Ok(_guard) = MEMORY_LOCK.lock() else { return };
            let mut noted = false;
            for (pid, list) in by_process(&self.sessions) {
                let k = match self.known.entry(pid) {
                    Entry::Occupied(k) => k.into_mut(),
                    Entry::Vacant(new) => {
                        // Aberto, mas nunca tocou: fica para quando tocar.
                        let Some(exe) = exe_of(pid).filter(|_| list.iter().any(|s| s.active)) else { continue };
                        new.insert(Known { label: label_of(&exe), exe: exe.to_lowercase(), level: 0.0, at: Instant::now() })
                    }
                };
                if !self.memory.contains_key(&k.exe) {
                    let (volume, muted) = list[0].read();
                    self.memory.insert(k.exe.clone(), Before { volume, muted, device: self.desk.policy.get(pid) });
                    noted = true;
                }
                // Anota antes de mexer: se o Lumen cair agora, dá para devolver.
                if std::mem::take(&mut noted) {
                    remember(&self.memory);
                }
                self.desk.steer(pid, &list, &way(&legs(&k.label), self.default.as_deref()));
            }
        }

        pub fn listen(&mut self) {
            if !meter::watched() {
                return;
            }
            for s in &self.sessions {
                if let Some(k) = self.known.get_mut(&s.pid) {
                    let peak = s.peak();
                    if peak >= k.level || k.at.elapsed() > Duration::from_millis(50) {
                        (k.level, k.at) = (peak, Instant::now());
                    }
                }
            }
        }

        /// Os programas abertos no som, em ordem. `volume`: o de cada um, em %.
        pub fn programs(&self, volume: impl Fn(&str) -> u8) -> Vec<Program> {
            let mut list: BTreeMap<&str, f32> = BTreeMap::new();
            for k in self.known.values() {
                let l = list.entry(&k.label).or_default();
                *l = l.max(if k.at.elapsed() < Duration::from_millis(350) { k.level } else { 0.0 });
            }
            list.into_iter().map(|(n, l)| Program { name: n.to_string(), level: meter::scale(db(l), volume(n) as f32) }).collect()
        }
    }

    impl Drop for ComputerSound {
        fn drop(&mut self) {
            self.desk.copies.clear();
            mend();
        }
    }

    /// O som do navegador embutido. Ele é nosso: não há o que devolver.
    pub struct BrowserRoute {
        desk: Desk,
        sessions: Vec<Session>,
        looked: Option<Instant>,
        legs: Vec<Leg>,
    }

    impl BrowserRoute {
        pub fn open() -> Option<Self> {
            Some(Self { desk: Desk::open()?, sessions: vec![], looked: None, legs: vec![] })
        }

        pub fn alive(&mut self) -> bool {
            true
        }

        pub fn apply(&mut self, legs: &[Leg]) {
            if legs == self.legs && self.looked.is_some_and(|t| t.elapsed() < LOOK) {
                return;
            }
            (self.looked, self.legs) = (Some(Instant::now()), legs.to_vec());
            let tree = Processes::now();
            self.sessions = Session::all(&self.desk.devices).unwrap_or_default();
            self.sessions.retain(|s| tree.browser(s.pid));
            self.desk.keep(&self.sessions.iter().map(|s| s.pid).collect());
            let way = way(legs, default_device().as_deref());
            for (pid, list) in by_process(&self.sessions) {
                self.desk.steer(pid, &list, &way);
            }
        }

        pub fn settling(&self) -> bool {
            false
        }

        pub fn listen(&mut self) {
            if meter::watched() {
                let peak = self.sessions.iter().map(Session::peak).fold(0.0, f32::max);
                meter::put(meter::BROWSER, meter::scale(db(peak), 100.0));
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Numa máquina sem placa de som (a do GitHub) tudo responde "não", sem cair.
        #[test]
        fn a_computer_without_sound_does_not_crash() {
            eprintln!("padrão: {:?} · muda a saída dos programas: {}", default_device(), supported());
            if let Some(mut pc) = ComputerSound::open() {
                pc.take();
                pc.apply(|_| vec![(None, 100)]);
                eprintln!("saídas: {:?} · programas: {:?}", pc.outputs(), pc.programs(|_| 100));
            }
            assert!(!mend());
        }

        #[test]
        fn processes_know_who_opened_them() {
            let mut c = std::process::Command::new("cmd").args(["/c", "ping -n 3 127.0.0.1 >nul"]).spawn().unwrap();
            let p = Processes::now();
            assert!(p.own(c.id()) && !p.browser(c.id()));
            assert!(!p.own(4), "o processo do sistema não é nosso");
            let exe = exe_of(c.id()).unwrap();
            assert!(exe.to_lowercase().ends_with("cmd.exe"), "{exe}");
            assert!(!label_of(&exe).is_empty());
            let _ = c.kill();
            let _ = c.wait();
        }

        #[test]
        fn what_a_program_had_is_kept_in_a_file() {
            let dir = std::env::temp_dir().join(format!("lumen-som-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            set_memory(dir.join("som.json"));
            let m = Memory::from([(r"c:\vlc.exe".to_string(), Before { volume: 0.5, muted: false, device: String::new() })]);
            remember(&m);
            assert_eq!(remembered(), m);
            remember(&Memory::new());
            assert!(!dir.join("som.json").exists());
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loudest_output_is_the_main_one() {
        let leg = |d: &str, v| (Some(d.to_string()), v);
        assert_eq!(way(&[], Some("mesa")), Way::default(), "nenhuma marcada: mudo");
        let w = way(&[leg("fone", 50), leg("mesa", 100)], None);
        assert_eq!(w.main, Some(("mesa".into(), 100)));
        assert_eq!(w.copies, [("fone".into(), 0.125)]);
        // "Padrão do sistema" é a mesma saída: uma vez só, na mais alta.
        let w = way(&[(None, 40), leg("mesa", 80)], Some("mesa"));
        assert_eq!(w, Way { main: Some(("mesa".into(), 80)), copies: vec![] });
        // Tudo no zero: a principal no zero, sem cópias.
        assert_eq!(way(&[leg("a", 0), leg("b", 0)], None), Way { main: Some(("a".into(), 0)), copies: vec![] });
        assert_eq!(way(&[(None, 100)], None), Way::default(), "sem saber a padrão, não mexe em caixa nenhuma");
    }

    #[test]
    fn finds_the_family_of_a_process() {
        let p = HashMap::from([(10, 1), (20, 10), (30, 20), (40, 2), (50, 50), (60, 61), (61, 60)]);
        assert!(under(&p, 30, 10) && under(&p, 10, 10));
        assert!(!under(&p, 40, 10));
        assert!(!under(&p, 50, 10) && !under(&p, 60, 10), "números repetidos não dão voltas");
    }

    #[test]
    fn what_was_saved_opens_again() {
        let m = Memory::from([("c:\\x.exe".to_string(), Before { volume: 0.25, muted: true, device: "d".into() })]);
        assert_eq!(serde_json::from_str::<Memory>(&serde_json::to_string(&m).unwrap()).unwrap(), m);
    }
}
