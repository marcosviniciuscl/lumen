// Mídia na interface: endereço dos arquivos, miniaturas, importação e
// sincronia do vídeo com o estado ao vivo.
import { api, inNet, inTauri, type ItemKind, type MediaImport, type MediaItem, type Playback } from "./api";
import { mock } from "./mock";
import { now } from "./clock";
import { refuseMedia } from "./recovery.svelte";

let folder: string | null = null;
let toUrl: ((path: string) => string) | null = null;

/** Prepara o endereço dos arquivos (chamar uma vez ao abrir a janela). */
export async function initMedia() {
  if (!inTauri || toUrl) return;
  folder = await api.mediaFolder();
  const { convertFileSrc } = await import("@tauri-apps/api/core");
  toUrl = convertFileSrc;
}

/** Endereço que a janela consegue abrir para um arquivo da pasta de mídia. */
/** Foto, vídeo ou áudio da Mídia (não é letra: abre na Mídia, não em Músicas). */
export function isMediaItem(kind: ItemKind): boolean {
  return kind === "video" || kind === "image" || kind === "audio";
}

/** Vídeo que fica no celular (remote.rs): o telão o lê direto; as telas pela rede, pelo servidor. */
export const isRemote = (file: string) => file.startsWith("celular:");

export function mediaUrl(file: string | null | undefined): string {
  if (!file || (isRemote(file) && !inNet)) return "";
  if (file.startsWith("blob:") || file.startsWith("http")) return file; // modo demonstração
  if (inNet) return `/media/${encodeURIComponent(file)}`;
  if (!toUrl || folder === null) return "";
  const sep = folder.includes("\\") ? "\\" : "/";
  return toUrl(`${folder}${sep}${file}`);
}

export function fmtTime(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const mm = String(Math.floor(s / 60) % 60);
  const ss = String(s % 60).padStart(2, "0");
  return h ? `${h}:${mm.padStart(2, "0")}:${ss}` : `${mm}:${ss}`;
}

export function fmtSize(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1).replace(".", ",")} GB`;
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return `${Math.max(1, Math.round(bytes / 1e3))} KB`;
}

/** Posição atual do vídeo no ar (ms). */
export function playbackPosition(p: Playback, at = now()): number {
  return p.playing ? p.position_ms + Math.max(0, at - p.at_ms) : p.position_ms;
}

/**
 * Escolhe arquivos e importa. No app usa o seletor do sistema; no navegador
 * (demonstração) usa um <input type=file>.
 */
export async function pickAndImport(kind: "image" | "video" | "audio" | "any", background: boolean): Promise<MediaImport | null> {
  if (inTauri) {
    const [img, vid, aud] = await api.mediaExtensions();
    const { open } = await import("@tauri-apps/plugin-dialog");
    const filters =
      kind === "image"
        ? [{ name: "Imagens", extensions: img }]
        : kind === "video"
          ? [{ name: "Vídeos", extensions: vid }]
          : kind === "audio"
            ? [{ name: "Áudios", extensions: aud }]
            : [{ name: "Imagens e vídeos", extensions: [...img, ...vid] }];
    const picked = await open({ multiple: true, filters });
    if (!picked) return null;
    const paths = Array.isArray(picked) ? picked : [picked];
    return importPaths(paths, background);
  }
  const files = await browserPick(kind);
  if (!files.length) return null;
  return importBrowserFiles(files, background);
}

/** Modo demonstração: arquivos do navegador (seletor ou arrastados). */
export function importBrowserFiles(files: File[], background: boolean): MediaImport {
  const res = mock.importFiles(files, background);
  void processAll(res.added);
  return res;
}

/** Importa caminhos (do seletor ou arrastados para a janela). */
export async function importPaths(paths: string[], background: boolean): Promise<MediaImport> {
  const res = await api.importMedia(paths, background);
  void processAll(res.added);
  return res;
}

function browserPick(kind: "image" | "video" | "audio" | "any"): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    input.accept = kind === "image" ? "image/*" : kind === "video" ? "video/*" : kind === "audio" ? "audio/*" : "image/*,video/*";
    input.onchange = () => resolve([...(input.files ?? [])]);
    input.click();
  });
}

async function processAll(items: MediaItem[]) {
  // Um por vez: abrir vários vídeos juntos pesa em computador fraco.
  for (const m of items) {
    try {
      await processMedia(m);
    } catch {
      // Codec que falta (ex.: vídeo HEVC de celular): a tela avisa o usuário.
      window.dispatchEvent(new CustomEvent("lumen-media-error", { detail: m }));
    }
  }
}

/**
 * Descobre tamanho/duração e gera a miniatura (320 px) a partir de um quadro do
 * vídeo ou da própria imagem. Assim a biblioteca não carrega fotos de 20 MB
 * nem abre vários vídeos só para mostrar a grade.
 */
export async function processMedia(m: MediaItem): Promise<void> {
  if (m.kind !== "image") refuseMedia();
  const url = mediaUrl(m.file);
  if (m.kind === "audio") {
    // Áudio: só a duração.
    const a = new Audio();
    a.preload = "metadata";
    a.src = url;
    await new Promise<void>((ok, fail) => {
      a.onloadedmetadata = () => ok();
      a.onerror = () => fail(new Error("áudio não abre"));
      setTimeout(() => fail(new Error("tempo esgotado")), 15000);
    });
    const ms = Number.isFinite(a.duration) ? Math.round(a.duration * 1000) : 0;
    await api.setMediaInfo(m.id, { width: 0, height: 0, duration_ms: ms });
    return;
  }
  if (m.kind === "image") {
    const img = new Image();
    img.decoding = "async";
    img.src = url;
    await img.decode();
    await saveThumb(m, img, img.naturalWidth, img.naturalHeight, 0);
    return;
  }
  const v = frameVideo(url);
  try {
    await waitMetadata(v);
    // WebM gravado por navegador/celular às vezes não informa a duração:
    // pular para o fim obriga o navegador a calcular.
    if (!Number.isFinite(v.duration)) {
      await new Promise<void>((ok) => {
        v.ondurationchange = () => Number.isFinite(v.duration) && ok();
        v.currentTime = 1e9;
        setTimeout(ok, 4000);
      });
    }
    const duration = Number.isFinite(v.duration) ? Math.round(v.duration * 1000) : 0;
    await seek(v, Math.min(1, v.duration / 10 || 0));
    if (!v.videoWidth) throw new Error("sem imagem");
    await saveThumb(m, v, v.videoWidth, v.videoHeight, duration);
  } finally {
    dropVideo(v);
  }
}

async function saveThumb(m: MediaItem, source: CanvasImageSource, w: number, h: number, duration: number) {
  await api.setMediaInfo(m.id, { width: w, height: h, duration_ms: duration });
  const tw = 320;
  const th = Math.round((tw * h) / w) || 180;
  const canvas = document.createElement("canvas");
  canvas.width = tw;
  canvas.height = th;
  canvas.getContext("2d")!.drawImage(source, 0, 0, tw, th);
  const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, "image/jpeg", 0.8));
  if (blob) await api.saveMediaThumb(m.id, [...new Uint8Array(await blob.arrayBuffer())]);
}

/**
 * `<video>` só para tirar quadros (miniatura, linha do tempo). Fica dentro da
 * página, num canto, com 2 px e quase transparente: o WebKitGTK (Linux) não
 * desenha os quadros de um vídeo fora da página, e no canvas eles saem pretos.
 */
function frameVideo(url: string): HTMLVideoElement {
  refuseMedia();
  const v = document.createElement("video");
  v.muted = true;
  v.preload = "auto";
  v.playsInline = true;
  v.setAttribute("aria-hidden", "true");
  v.style.cssText = "position:fixed;left:0;top:0;width:2px;height:2px;opacity:0.01;pointer-events:none;z-index:-1";
  document.body.appendChild(v);
  v.src = url;
  return v;
}

function dropVideo(v: HTMLVideoElement) {
  v.removeAttribute("src");
  v.load();
  v.remove();
}

function waitMetadata(v: HTMLVideoElement): Promise<void> {
  return new Promise<void>((ok, fail) => {
    if (v.readyState >= 1) return ok();
    v.onloadedmetadata = () => ok();
    v.onerror = () => fail(new Error("vídeo não abre"));
    setTimeout(() => fail(new Error("tempo esgotado")), 15000);
  });
}

function seek(v: HTMLVideoElement, t: number): Promise<void> {
  return new Promise<void>((ok) => {
    v.onseeked = () => ok();
    v.currentTime = t;
    setTimeout(ok, 4000);
  });
}

/**
 * Refaz, uma vez, a miniatura dos vídeos que ficaram sem ela ou com ela preta
 * (antes, no Linux, o quadro saía sempre preto). Um por vez, sem pressa.
 */
export async function repairVideoThumbs() {
  if (!inTauri) return;
  await initMedia();
  const KEY = "lumen-thumbs-repaired";
  const done = new Set<string>(JSON.parse(localStorage.getItem(KEY) || "[]"));
  const bad = new Set(await api.blackVideoThumbs().catch(() => [] as number[]));
  if (!bad.size) return;
  const videos = await api.listMedia("videos", "").catch(() => [] as MediaItem[]);
  for (const m of videos) {
    const id = `${m.id}:${m.file}`;
    if (!bad.has(m.id) || done.has(id)) continue;
    try {
      await processMedia(m);
    } catch {
      // Vídeo que não abre: a Mídia já avisa; não tenta de novo.
    }
    done.add(id);
    localStorage.setItem(KEY, JSON.stringify([...done]));
  }
}

/**
 * Mantém um <video>/<audio> sincronizado com o estado ao vivo: toca/pausa e
 * corrige a posição quando passa de `toleranceMs` de diferença.
 *
 * Cada correção é um salto (o decodificador recomeça do quadro-chave), então
 * fora dos comandos do operador a tolerância é alta: pular a cada poucos
 * segundos é o que faz o vídeo engasgar no telão.
 */
export function syncVideo(v: HTMLMediaElement, p: Playback, looped: boolean, durationMs: number, toleranceMs = 400) {
  let target = playbackPosition(p);
  if (durationMs > 0 && target > durationMs) target = looped ? target % durationMs : durationMs;
  const diff = Math.abs(v.currentTime * 1000 - target);
  const nearLoopSeam = looped && durationMs > 0 && durationMs - diff < toleranceMs;
  // Ainda carregando: espera ter dados antes de pular (senão trava no início).
  if (diff > toleranceMs && !nearLoopSeam && v.readyState >= 1) v.currentTime = target / 1000;
  v.loop = looped;
  if (p.playing && v.paused && !(v.ended && !looped)) v.play().catch(() => {});
  if (!p.playing && !v.paused) v.pause();
}

/** Muda só quando chega um comando de reprodução (tocar, pausar, pular). */
export function playbackKey(p: Playback | null | undefined): string {
  return p ? `${p.playing}|${p.position_ms}|${p.at_ms}` : "";
}

// Quadros da linha do tempo do vídeo (tela Ao vivo), guardados por arquivo.
const frameCache = new Map<string, Promise<string[]>>();

/** `n` quadros espalhados pelo vídeo, em JPEG pequeno (data URL). */
export function videoFrames(file: string, n = 8): Promise<string[]> {
  let p = frameCache.get(file);
  if (!p) {
    p = grabFrames(mediaUrl(file), n);
    frameCache.set(file, p);
    p.catch(() => frameCache.delete(file));
  }
  return p;
}

async function grabFrames(url: string, n: number): Promise<string[]> {
  const v = frameVideo(url);
  try {
    await waitMetadata(v);
    const d = v.duration;
    if (!Number.isFinite(d) || d <= 0 || !v.videoWidth) throw new Error("sem duração");
    const canvas = document.createElement("canvas");
    canvas.width = 192;
    canvas.height = Math.round((192 * v.videoHeight) / v.videoWidth) || 108;
    const ctx = canvas.getContext("2d")!;
    const out: string[] = [];
    for (let i = 0; i < n; i++) {
      await seek(v, (d * (i + 0.5)) / n);
      ctx.drawImage(v, 0, 0, canvas.width, canvas.height);
      out.push(canvas.toDataURL("image/jpeg", 0.7));
    }
    return out;
  } finally {
    dropVideo(v);
  }
}
