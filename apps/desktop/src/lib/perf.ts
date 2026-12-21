// Perfis de desempenho: espelho de crates/lumen-core/src/perf.rs.
// No app de verdade quem decide é o Rust; as funções daqui servem ao modo
// demonstração (navegador comum) e à detecção da placa de vídeo pela WebView.

export type Profile = "light" | "balanced" | "full" | "custom";
export type Resolution = "p720" | "p1080" | "native";
export type GpuKind = "none" | "integrated" | "dedicated" | "unknown";

export type PerfSettings = {
  profile: Profile;
  transitions: boolean;
  ui_animations: boolean;
  text_effects: boolean;
  live_thumbnails: boolean;
  video_backgrounds: boolean;
  camera_preview_fps: number;
  max_outputs: number;
  output_resolution: Resolution;
  hw_decode: boolean;
  max_cameras: number;
  /** Telões HDMI com o renderizador nativo (wgpu + libmpv). */
  native_render: boolean;
  /** API gráfica do telão nativo. */
  render_backend: RenderBackend;
  /** Quadros por segundo dos telões nativos (0 = igual ao monitor). */
  output_fps: number;
};
export type RenderBackend = "auto" | "vulkan" | "gl" | "dx12";

export type HardwareInfo = {
  os: string;
  cpu: string;
  threads: number;
  ram_mb: number;
  gpu: GpuKind;
  gpu_name: string;
  driver_problem?: boolean;
};

export type Recommendation = { hardware: HardwareInfo; profile: Profile; reasons: string[] };

export function forProfile(profile: Profile): PerfSettings {
  switch (profile) {
    case "light":
      return {
        profile, transitions: false, ui_animations: false, text_effects: false, live_thumbnails: false,
        video_backgrounds: false, camera_preview_fps: 1, max_outputs: 2, output_resolution: "p720",
        hw_decode: false, max_cameras: 1, native_render: true, render_backend: "auto", output_fps: 0,
      };
    case "full":
      return {
        profile, transitions: true, ui_animations: true, text_effects: true, live_thumbnails: true,
        video_backgrounds: true, camera_preview_fps: 15, max_outputs: 6, output_resolution: "native",
        hw_decode: true, max_cameras: 4, native_render: true, render_backend: "auto", output_fps: 0,
      };
    default:
      return {
        profile: "balanced", transitions: true, ui_animations: true, text_effects: true, live_thumbnails: true,
        video_backgrounds: true, camera_preview_fps: 5, max_outputs: 3, output_resolution: "p1080",
        hw_decode: true, max_cameras: 2, native_render: true, render_backend: "auto", output_fps: 0,
      };
  }
}

/** Nome da placa de vídeo que esta janela está usando para desenhar. */
export function webglRenderer(): string | null {
  try {
    const canvas = document.createElement("canvas");
    const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl")) as WebGLRenderingContext | null;
    // Sem WebGL nenhum: quase certo que não há aceleração.
    if (!gl) return "software (sem WebGL)";
    const ext = gl.getExtension("WEBGL_debug_renderer_info");
    const name = ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
    gl.getExtension("WEBGL_lose_context")?.loseContext();
    return String(name ?? "");
  } catch {
    return null;
  }
}

export function classifyGpu(name: string): GpuKind {
  const n = name.toLowerCase();
  if (!n.trim()) return "unknown";
  if (["llvmpipe", "softpipe", "swiftshader", "software", "basic render", "lavapipe"].some((s) => n.includes(s))) return "none";
  if (["geforce", "quadro", "rtx", "gtx", "nvidia", "radeon rx", "radeon pro", "arc a"].some((s) => n.includes(s))) return "dedicated";
  return "integrated";
}

const gb = (mb: number) => `${(mb / 1024).toFixed(1).replace(".", ",")} GB`;

export function recommend(hw: HardwareInfo): Recommendation {
  const reasons: string[] = [];
  let light = false;
  const gpuName = hw.gpu_name.slice(0, 80) || "sem nome";
  if (hw.gpu === "none" && hw.driver_problem) {
    light = true;
    reasons.push(`Placa de vídeo encontrada (${gpuName}), mas o driver não está funcionando. Atualize o driver de vídeo e examine de novo`);
  } else if (hw.gpu === "none") {
    light = true;
    reasons.push("Sem placa de vídeo: o processador vai desenhar tudo sozinho");
  } else if (hw.gpu === "integrated") reasons.push(`Vídeo integrado (${gpuName})`);
  else if (hw.gpu === "dedicated") reasons.push(`Placa de vídeo dedicada (${gpuName})`);
  else reasons.push("Não deu para identificar a placa de vídeo");

  if (hw.ram_mb > 0 && hw.ram_mb < 4096) {
    light = true;
    reasons.push(`Pouca memória (${gb(hw.ram_mb)})`);
  } else if (hw.ram_mb > 0) reasons.push(`${gb(hw.ram_mb)} de memória`);

  if (hw.threads <= 2) {
    light = true;
    reasons.push(`Processador com ${hw.threads} núcleo(s)`);
  } else reasons.push(`Processador com ${hw.threads} núcleos`);

  const ramKnown = hw.ram_mb > 0;
  let profile: Profile = "balanced";
  if (light) profile = "light";
  else if (hw.gpu === "dedicated" && (!ramKnown || hw.ram_mb >= 8192) && hw.threads >= 4) profile = "full";
  else if (hw.gpu === "integrated" && hw.ram_mb >= 16384 && hw.threads >= 8) profile = "full";
  return { hardware: hw, profile, reasons };
}

export const PROFILE_INFO: Record<Exclude<Profile, "custom">, { name: string; desc: string; points: string[] }> = {
  light: {
    name: "Leve",
    desc: "Para computador fraco ou sem placa de vídeo",
    points: ["Troca de slide em corte seco", "Sem sombras nem animações", "Miniaturas só com texto", "Sem vídeo de fundo · 1 câmera"],
  },
  balanced: {
    name: "Equilibrado",
    desc: "Para a maioria dos computadores",
    points: ["Transições suaves", "Miniaturas iguais ao telão", "Vídeos de fundo em Full HD", "Até 2 câmeras e 3 telas"],
  },
  full: {
    name: "Completo",
    desc: "Para computador com placa de vídeo",
    points: ["Tudo ligado", "Telão na resolução do monitor (até 4K)", "Até 4 câmeras e 6 telas", "Prévias de câmera fluidas"],
  },
};
