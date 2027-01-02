// Tela de Som: saídas, canais e para onde vai cada som (espelho de lumen-core/src/mixer.rs).
import type { AudioDevice, GeneralSettings, LiveState } from "./api";
import { busOf } from "./scenes";

export const CHURCH = "igreja";
export const TECH = "tecnico";

export type SoundOut = { id: string; name: string; device: string | null; volume: number };
export type ChannelId = "video" | "music" | "quiz" | "browser";
export type SoundSettings = {
  outs: SoundOut[];
  routes: Record<ChannelId, string[]>;
  /** Volume e mudo do navegador inteiro (cada página ainda tem o seu). */
  browser_volume: number;
  browser_muted: boolean;
  preview_volume: number;
  preview_muted: boolean;
  /** O som do computador inteiro passa pelo Lumen (Linux e Windows). */
  computer: boolean;
  /** Quantos dB abaixo do máximo os picos do vídeo, da música e do quiz podem chegar (0 = livre). */
  limit: number;
  /** Programas já ajustados; um novo começa só no técnico. */
  programs: ProgramSound[];
  /** Quando sai o som de cada janela capturada; sem ajuste, só com ela no telão. */
  sources: SourceSound[];
};
export type When = "on_air" | "always" | "never";
/** `program`: de quem é o som (`null`: o da janela, achado pelo nome). */
export type SourceSound = { id: string; when: When; program: string | null };
export type ProgramSound = { name: string; volume: number; muted: boolean; routes: string[] };
/** O que o programa conta: `programs` são os abertos no som agora. */
export type ComputerInfo = { supported: boolean; on: boolean; programs: { name: string; level: number }[];
  /** Programas cujo som segue uma fonte capturada (`id`); `on`: saindo nas caixas agora. */
  follows: { program: string; id: string; when: When; on: boolean }[] };

export const defaultSound = (): SoundSettings => ({
  outs: [
    { id: CHURCH, name: "Igreja", device: null, volume: 100 },
    { id: TECH, name: "Técnico", device: null, volume: 100 },
  ],
  routes: { video: [CHURCH], music: [CHURCH], quiz: [CHURCH], browser: [CHURCH] },
  browser_volume: 100,
  browser_muted: false,
  preview_volume: 100,
  preview_muted: false,
  computer: false,
  limit: 3,
  programs: [],
  sources: [],
});

/** As saídas com o aparelho de cada uma: o da igreja e o do técnico são os das configurações gerais. */
export function soundOuts(g: GeneralSettings): SoundOut[] {
  const fixed = defaultSound().outs.map((b) => g.sound.outs.find((o) => o.id === b.id) ?? b);
  return [
    { ...fixed[0], device: g.audio_device },
    { ...fixed[1], device: g.tech_device },
    ...g.sound.outs.filter((o) => o.id !== CHURCH && o.id !== TECH),
  ];
}

/** Muda uma saída (ou cria, se o id é novo). */
export function withOut(g: GeneralSettings, o: SoundOut): Partial<GeneralSettings> {
  const outs = soundOuts(g);
  const i = outs.findIndex((x) => x.id === o.id);
  if (i < 0) outs.push(o);
  else outs[i] = o;
  return {
    audio_device: outs[0].device,
    tech_device: outs[1].device,
    sound: { ...g.sound, outs: outs.map((x) => (x.id === CHURCH || x.id === TECH ? { ...x, device: null } : x)) },
  };
}

export function withoutOut(g: GeneralSettings, id: string): Partial<GeneralSettings> {
  const r = g.sound.routes;
  const off = (l: string[]) => l.filter((x) => x !== id);
  return {
    sound: {
      ...g.sound,
      outs: g.sound.outs.filter((o) => o.id !== id),
      routes: { video: off(r.video), music: off(r.music), quiz: off(r.quiz), browser: off(r.browser) },
      programs: g.sound.programs.map((p) => ({ ...p, routes: off(p.routes) })),
    },
  };
}

/** Liga ou desliga um canal numa saída. */
export function withRoute(g: GeneralSettings, c: ChannelId, id: string): Partial<GeneralSettings> {
  const l = g.sound.routes[c];
  const routes = { ...g.sound.routes, [c]: l.includes(id) ? l.filter((x) => x !== id) : [...l, id] };
  return { sound: { ...g.sound, routes } };
}

/** O ajuste de um programa (igual ao `program` do Rust). */
export const programOf = (g: GeneralSettings, name: string): ProgramSound =>
  g.sound.programs.find((p) => p.name === name) ?? { name, volume: 100, muted: false, routes: [TECH] };

export const sourceOf = (g: GeneralSettings, id: string): SourceSound =>
  g.sound.sources.find((s) => s.id === id) ?? { id, when: "on_air", program: null };

export const withSource = (g: GeneralSettings, s: SourceSound): Partial<GeneralSettings> =>
  ({ sound: { ...g.sound, sources: [...g.sound.sources.filter((x) => x.id !== s.id), s] } });

export function withProgram(g: GeneralSettings, p: ProgramSound): Partial<GeneralSettings> {
  const has = g.sound.programs.some((x) => x.name === p.name);
  const programs = has ? g.sound.programs.map((x) => (x.name === p.name ? p : x)) : [...g.sound.programs, p];
  return { sound: { ...g.sound, programs } };
}

const sink = (d: string) => d.slice(d.indexOf("/") + 1);

/** Por que esta saída não toca (ou `null`, se toca). */
export function outProblem(o: SoundOut, outs: SoundOut[], devices: AudioDevice[]): string | null {
  if (!o.device) return o.id === CHURCH ? null : "Sem aparelho: não toca";
  if (devices.length && !devices.some((d) => d.name === o.device)) return "Aparelho desligado";
  if (o.id === CHURCH) return null;
  const first = outs.find((x) => x.device && sink(x.device) === sink(o.device!));
  if (!first || first.id === o.id) return null;
  return first.id === CHURCH && o.id === TECH ? "É o aparelho da igreja: fica sem som" : `Mesmo aparelho de “${first.name}”`;
}

/** Programa que ninguém ajustou ainda e que não sai em lugar nenhum (o técnico não toca). */
export const newAndSilent = (g: GeneralSettings, name: string, devices: AudioDevice[]) =>
  !g.sound.programs.some((p) => p.name === name) && !!outProblem(soundOuts(g)[1], soundOuts(g), devices);

/** A cor de cada saída na mesa: igreja roxa, técnico rosa, as outras em rodízio. */
export function outColor(outs: SoundOut[], id: string): string {
  if (id === CHURCH) return "var(--pr)";
  if (id === TECH) return "#f472b6";
  const more = ["#3ea6ff", "#22c7b8", "#e0a03c", "#9ccc3c"];
  return more[Math.max(0, outs.findIndex((o) => o.id === id) - 2) % more.length];
}

/** Medidor depois de mais um volume: 60 dB na escala toda, na curva da libmpv. */
export const after = (level: number, volume: number) =>
  level > 0 && volume > 0 ? Math.max(0, level + Math.log10(volume / 100)) : 0;

/** Quanto da música a cena no ar deixa (igual ao `SceneSound::music` do Rust). */
export function sceneMusic(s: LiveState): number {
  if (!s.scene_set.on) return 1;
  const sound = s.scene_set.scenes.find((x) => x.id === busOf(s, "main").program)?.sound;
  return sound === "mute" ? 0 : sound === "duck" ? 0.45 : 1;
}
