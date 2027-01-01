//! No Windows, tudo o que o Lumen abriu (ffmpeg das câmeras, navegador embutido, link do quiz) fecha
//! junto com ele, mesmo numa queda: um "Job" do sistema acaba com todos quando o último a segurá-lo
//! some. No Linux quem faz isso é o `PR_SET_PDEATHSIG` de cada um.

use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::Threading::GetCurrentProcess;

/// Chamar no começo do `main`, depois de passar a vez ao launcher (ele fica de fora).
pub fn close_together() -> windows::core::Result<()> {
    // SAFETY: a estrutura é do tipo e do tamanho que o sistema pede. O Job fica aberto de propósito
    // até o Lumen acabar: fechá-lo antes fecharia o próprio Lumen.
    unsafe {
        let job = CreateJobObjectW(None, None)?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of_val(&info) as u32)?;
        AssignProcessToJobObject(job, GetCurrentProcess())
    }
}
