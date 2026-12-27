// Cenas: tipos (iguais aos do núcleo em Rust) e a mesma lógica para o modo
// demonstração do navegador. Ver crates/lumen-core/src/scenes.rs.
import type { LiveState } from "./api";

export const SLOTS = 3;

/** Foto da Mídia (em geral atrás de tudo). Os campos ausentes valem o padrão do Rust. */
export type PhotoKind = {
  type: "photo";
  file: string;
  /** Ampliação em % (100 a 400). */
  zoom?: number;
  /** Que parte aparece, 0 a 100 (0 = esquerda/cima). */
  pan_x?: number;
  pan_y?: number;
  /** Quartos de volta no sentido horário. */
  turn?: number;
  /** Quanto escurece, em %. */
  dark?: number;
};
export type LayerKind =
  /** Fonte fixa (`source`, id da câmera: celular, webcam, tela, janela, página…)
   * ou, sem ela, a câmera da vaga `slot`. */
  | { type: "camera"; slot: number; source?: string | null }
  | { type: "projection" }
  | { type: "caption" }
  | { type: "name" }
  | { type: "logo" }
  | { type: "background" }
  | PhotoKind;
export type Fit = "fill" | "fit" | "crop";
export type Strength = "none" | "soft" | "strong";
export type Enter = "none" | "fade" | "slide_left" | "slide_up";
/** Corte da fonte (Alt + arrastar a borda, como no OBS), em % da fonte de cada lado. */
export type Crop = { left: number; top: number; right: number; bottom: number };
export const NO_CROP: Crop = { left: 0, top: 0, right: 0, bottom: 0 };
export const hasCrop = (c: Crop | undefined) => !!c && (c.left || c.top || c.right || c.bottom) > 0;
/** Caixa da fonte inteira (sem corte), em % do quadro. */
export function sourceBox(l: Pick<Layer, "x" | "y" | "w" | "h" | "crop">) {
  const c = l.crop ?? NO_CROP;
  const w = l.w / Math.max(0.01, 1 - (c.left + c.right) / 100);
  const h = l.h / Math.max(0.01, 1 - (c.top + c.bottom) / 100);
  return { x: l.x - (w * c.left) / 100, y: l.y - (h * c.top) / 100, w, h };
}

/** Onde a foto `iw`×`ih` (já girada) fica numa caixa `bw`×`bh` (igual ao `photo_rect` do Rust). */
export function photoRect(bw: number, bh: number, iw: number, ih: number, l: PhotoKind & { fit: Fit }) {
  const kx = bw / Math.max(1, iw), ky = bh / Math.max(1, ih);
  const k = ((l.fit === "fit" ? Math.min(kx, ky) : Math.max(kx, ky)) * (l.zoom ?? 100)) / 100;
  const w = Math.max(1, iw) * k, h = Math.max(1, ih) * k;
  return { x: ((bw - w) * (l.pan_x ?? 50)) / 100, y: ((bh - h) * (l.pan_y ?? 50)) / 100, w, h };
}
const fullScreen = (l: Layer) => l.x <= 0 && l.y <= 0 && l.x + l.w >= 100 && l.y + l.h >= 100;
/** Uma imagem atrás de tudo apareceria nesta cena? Câmera, projeção ou logo na tela inteira cobrem. */
export const coversAll = (sc: SceneDef) =>
  sc.layers.some(
    (l) => l.visible && (l.type === "camera" || l.type === "projection" || l.type === "logo") && l.radius === 0 && fullScreen(l),
  );
/** A imagem está atrás do conteúdo da cena (só com fundo ou outras imagens por baixo)? */
export const isBehind = (layers: Layer[], photo: Layer) => {
  const i = layers.findIndex((l) => l.id === photo.id);
  return layers.slice(0, i).every((l) => l.type === "photo" || l.type === "background");
};
/** Imagem que faz o papel do fundo: atrás do conteúdo e na tela inteira. */
export const isBackdrop = (layers: Layer[], l: Layer) => l.type === "photo" && l.visible && fullScreen(l) && isBehind(layers, l);
/** Um layout pronto (`base`) com as imagens que a cena já tinha: as de trás continuam atrás; as da
 *  frente, na frente. Com imagem de fundo, o fundo escuro do layout não entra. (Igual ao `rebuild` do app.) */
export function withPhotos(base: Layer[], from: Layer[]): Layer[] {
  const photos = from.filter((l) => l.type === "photo");
  const back = photos.filter((l) => isBehind(from, l));
  const dark = from.some((l) => isBackdrop(from, l)) ? [] : base.filter((l) => l.type === "background");
  return [...dark, ...back, ...base.filter((l) => l.type !== "background"), ...photos.filter((l) => !back.includes(l))];
}
/** A imagem em outra cena: troca a que já está lá (mesmo id); senão entra atrás de tudo (`behind`) ou por cima. */
export function putPhoto(layers: Layer[], photo: Layer, behind: boolean): Layer[] {
  if (layers.some((l) => l.id === photo.id)) return layers.map((l) => (l.id === photo.id ? photo : l));
  if (!behind) return [...layers, photo];
  const dark = fullScreen(photo) ? [] : layers.filter((l) => l.type === "background");
  return [...dark, photo, ...layers.filter((l) => l.type !== "background")];
}

export type Layer = LayerKind & {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  visible: boolean;
  fit: Fit;
  radius: number;
  border: Strength;
  shadow: Strength;
  mirror: boolean;
  enter: Enter;
  enter_ms: number;
  crop?: Crop;
};
export type Trigger = "bible" | "song" | "video" | "black";
export type Auto = { on: Trigger; output: string };
export type SceneDef = { id: string; name: string; layers: Layer[]; auto: Auto[]; template: string | null };
export type SceneSet = { scenes: SceneDef[]; slots: (string | null)[]; speaker: string };
export type Bus = { output: string; program: string; preview: string; transition_ms: number; last_ms: number };

export type SceneCommand =
  | { type: "scene_preview"; output: string; scene: string }
  | { type: "scene_program"; output: string; scene: string }
  | { type: "scene_take"; output: string; cut?: boolean }
  | { type: "set_scene_transition"; output: string; ms: number }
  | { type: "save_scene"; scene: SceneDef }
  | { type: "delete_scene"; id: string }
  | { type: "move_scene"; id: string; to: number }
  | { type: "restore_scene"; id: string }
  | { type: "set_camera_slot"; slot: number; camera: string | null }
  | { type: "set_speaker"; name: string };

export const layerLabel: Record<LayerKind["type"], string> = {
  camera: "Câmera",
  projection: "Projeção",
  caption: "Legenda",
  name: "Nome do pregador",
  logo: "Logo",
  background: "Fundo",
  photo: "Imagem",
};
export const slotLabel = (slot: number) => (slot === 0 ? "Câmera principal" : `Câmera ${slot + 1}`);
/** Câmera que a camada mostra: a fonte fixa ou a da vaga. */
export const cameraOf = (set: SceneSet, l: LayerKind) =>
  l.type !== "camera" ? null : l.source ? l.source : (set.slots[l.slot] ?? null);
/** Título da camada. Com a lista de câmeras, a fonte fixa aparece pelo nome. */
export const layerTitle = (l: LayerKind, cameras: { id: string; name: string }[] = []) =>
  l.type !== "camera" ? layerLabel[l.type]
  : l.source ? (cameras.find((c) => c.id === l.source)?.name ?? "Fonte desligada")
  : slotLabel(l.slot);
/** A camada usa esta câmera (pela fonte fixa ou pela vaga em que ela está). */
export const usesCamera = (set: SceneSet, id: string) => (l: Layer) =>
  l.visible && l.type === "camera" && cameraOf(set, l) === id;
export const triggerLabel: Record<Trigger, string> = { bible: "projetar Bíblia", song: "projetar música", video: "tocar vídeo", black: "tela preta" };

export function layer(id: string, kind: LayerKind, x: number, y: number, w: number, h: number, extra: Partial<Layer> = {}): Layer {
  return {
    ...kind, id, x, y, w, h, visible: true, fit: "fill", radius: 0, border: "none", shadow: "none", mirror: false,
    enter: "none", enter_ms: 400, ...extra,
  } as Layer;
}

const nameTag = (x: number, y: number) => layer("nome", { type: "name" }, x, y, 34, 9, { enter: "slide_left" });

/** Modelos que já vêm no Lumen (iguais aos do núcleo). */
export function templates(): SceneDef[] {
  const cam = (slot: number): LayerKind => ({ type: "camera", slot });
  const def = (id: string, name: string, layers: Layer[]): SceneDef => ({ id, name, layers, auto: [], template: id });
  return [
    def("projecao", "Só projeção", [layer("projecao", { type: "projection" }, 0, 0, 100, 100)]),
    def("pastor-projecao", "Pastor + projeção", [
      layer("fundo", { type: "background" }, 0, 0, 100, 100),
      layer("camera", cam(0), 2, 26.5, 47, 47, { radius: 16, shadow: "soft" }),
      layer("projecao", { type: "projection" }, 51, 26.5, 47, 47, { radius: 16, shadow: "soft" }),
      nameTag(3.5, 62),
    ]),
    def("pastor", "Pastor", [layer("camera", cam(0), 0, 0, 100, 100), nameTag(4, 80)]),
    def("camera-2", "Câmera lá fora", [layer("camera", cam(1), 0, 0, 100, 100)]),
    def("projecao-canto", "Projeção + pastor no canto", [
      layer("projecao", { type: "projection" }, 0, 0, 100, 100),
      layer("camera", cam(0), 71, 69, 26, 26, { radius: 14, shadow: "strong" }),
    ]),
    def("louvor", "Louvor (celular)", [
      layer("camera", cam(2), 0, 0, 100, 100),
      layer("legenda", { type: "caption" }, 6, 76, 88, 17),
    ]),
    def("logo", "Logo / intervalo", [layer("logo", { type: "logo" }, 0, 0, 100, 100)]),
  ];
}

export const defaultSceneSet = (): SceneSet => ({ scenes: templates(), slots: Array(SLOTS).fill(null), speaker: "" });

/** Prévia/ar da saída (ar = primeira cena quando nunca mexeram). */
export function busOf(s: Pick<LiveState, "buses" | "scene_set">, output: string): Bus {
  const found = s.buses.find((b) => b.output === output);
  if (found) return found;
  const first = s.scene_set.scenes[0]?.id ?? "";
  return { output, program: first, preview: s.scene_set.scenes[1]?.id ?? first, transition_ms: 500, last_ms: 0 };
}

// ---------- Lógica para a demonstração (o computador usa o núcleo) ----------

function bus(s: LiveState, output: string): Bus {
  let b = s.buses.find((x) => x.output === output);
  if (!b) {
    b = busOf(s, output);
    s.buses.push(b);
  }
  return b;
}

function onAir(b: Bus, scene: string) {
  if (b.program === scene) return;
  b.preview = b.program;
  b.program = scene;
  b.last_ms = b.transition_ms;
}

const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));

/** Aplica um comando de cena. `false` se não for de cena. */
export function applySceneCommand(s: LiveState, cmd: { type: string } & Record<string, any>): boolean {
  const set = s.scene_set;
  const need = (id: string) => {
    if (!set.scenes.some((x) => x.id === id)) throw new Error(`cena ${id} não encontrada`);
  };
  const c = cmd as SceneCommand;
  switch (c.type) {
    case "scene_preview": need(c.scene); bus(s, c.output).preview = c.scene; return true;
    case "scene_program": need(c.scene); onAir(bus(s, c.output), c.scene); return true;
    case "scene_take": {
      const b = bus(s, c.output);
      [b.program, b.preview] = [b.preview, b.program];
      b.last_ms = c.cut ? 0 : b.transition_ms;
      return true;
    }
    case "set_scene_transition": bus(s, c.output).transition_ms = clamp(c.ms, 0, 5000); return true;
    case "save_scene": {
      const sc = structuredClone(c.scene);
      sc.name = sc.name.trim().slice(0, 60);
      if (!sc.name) throw new Error("dê um nome à cena");
      for (const l of sc.layers) {
        l.w = clamp(l.w, 1, 200); l.h = clamp(l.h, 1, 200);
        if (l.type === "camera") {
          l.slot = clamp(l.slot ?? 0, 0, SLOTS - 1);
          if (!l.source?.trim()) delete l.source;
        }
        if (l.type === "photo") {
          l.zoom = clamp(l.zoom ?? 100, 100, 400);
          l.dark = clamp(l.dark ?? 0, 0, 95);
        }
      }
      const i = set.scenes.findIndex((x) => x.id === sc.id);
      if (i >= 0) set.scenes[i] = sc;
      else set.scenes.push(sc);
      return true;
    }
    case "delete_scene": {
      if (set.scenes.length <= 1) throw new Error("precisa ficar pelo menos uma cena");
      set.scenes = set.scenes.filter((x) => x.id !== c.id);
      for (const b of s.buses) {
        if (b.program === c.id) b.program = set.scenes[0].id;
        if (b.preview === c.id) b.preview = set.scenes[0].id;
      }
      return true;
    }
    case "move_scene": {
      const i = set.scenes.findIndex((x) => x.id === c.id);
      if (i < 0) throw new Error("cena não encontrada");
      const [sc] = set.scenes.splice(i, 1);
      set.scenes.splice(Math.min(c.to, set.scenes.length), 0, sc);
      return true;
    }
    case "restore_scene": {
      const cur = set.scenes.find((x) => x.id === c.id);
      const t = cur?.template && templates().find((x) => x.id === cur.template);
      if (!cur || !t) throw new Error("esta cena não veio de um modelo");
      Object.assign(cur, { ...t, id: cur.id, auto: cur.auto });
      return true;
    }
    case "set_camera_slot": set.slots[c.slot] = c.camera; return true;
    case "set_speaker": set.speaker = c.name.trim().slice(0, 60); return true;
  }
  return false;
}

/** Cenas automáticas ao projetar Bíblia/música/vídeo ou ir ao preto. */
export function runAutos(before: LiveState, s: LiveState) {
  let t: Trigger | null = null;
  if (s.mode === "black" && before.mode !== "black") t = "black";
  else {
    const now = s.live?.item ?? s.live_media_item;
    const was = before.live?.item ?? before.live_media_item;
    if (now && now !== was) {
      const k = s.service.items.find((i) => i.id === now)?.kind;
      t = k === "bible" ? "bible" : k === "song" ? "song" : k === "video" ? "video" : null;
    }
  }
  if (!t) return;
  for (const sc of s.scene_set.scenes) for (const a of sc.auto) if (a.on === t) onAir(bus(s, a.output), sc.id);
}

/** Câmera nova ocupa a primeira vaga livre. */
export function fillSlots(s: LiveState) {
  for (const c of s.cameras) {
    if (s.scene_set.slots.includes(c.id)) continue;
    const free = s.scene_set.slots.indexOf(null);
    if (free >= 0) s.scene_set.slots[free] = c.id;
  }
}
