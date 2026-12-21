// Mudanças no desempenho feitas nas páginas de Configurações.
import { live } from "../../live.svelte";
import type { PerfSettings } from "../../perf";

/** Campos que os perfis Leve/Equilibrado/Completo definem: mexer vira "personalizado". */
const PROFILE_KEYS: (keyof PerfSettings)[] = [
  "transitions", "ui_animations", "text_effects", "live_thumbnails", "video_backgrounds",
  "camera_preview_fps", "max_outputs", "output_resolution", "hw_decode", "max_cameras",
];

export function tweakPerf(patch: Partial<PerfSettings>) {
  const p = live.perf;
  const touchesProfile = (Object.keys(patch) as (keyof PerfSettings)[]).some((k) => PROFILE_KEYS.includes(k) && patch[k] !== p[k]);
  live.perf = { ...p, ...patch, profile: touchesProfile ? "custom" : p.profile };
}
