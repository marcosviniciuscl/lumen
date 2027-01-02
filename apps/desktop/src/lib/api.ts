// Tipos espelhados do núcleo em Rust (crates/lumen-core/src/model.rs) e
// funções para chamar os comandos do Tauri.
import type { ComputerInfo, SoundSettings } from "./mixer";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { debugOn, dlog } from "./debug";
import { listen } from "@tauri-apps/api/event";
import { mock } from "./mock";
import { net } from "./net";
import { now } from "./clock";
import type { PerfSettings, Recommendation } from "./perf";
import type { Bus, SceneCommand, SceneSet } from "./scenes";
import type { Interactive, InteractiveCommand } from "./interactive";

/** Rodando dentro do app (Tauri) ou num navegador comum (modo demonstração). */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Tela pela rede: a interface servida pelo próprio Lumen (porta 7070) e
 * aberta no navegador de uma TV, celular ou outro computador. O modo
 * demonstração (`npm run dev`, sem o app) continua usando dados de exemplo.
 */
export const inNet = !inTauri && typeof window !== "undefined" && !import.meta.env.DEV;

function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const p = inTauri ? tauriInvoke<T>(cmd, args) : inNet ? (net.invoke(cmd, args) as Promise<T>) : (mock.invoke(cmd, args) as Promise<T>);
  // Modo de depuração: anota o que falhou e com que dados.
  if (!debugOn() || cmd === "ui_log") return p;
  return p.catch((e) => {
    dlog(() => `chamada ${cmd} falhou: ${e} · ${(JSON.stringify(args) ?? "").slice(0, 400)}`);
    throw e;
  });
}

export type Theme = "dark" | "light" | "system";

export type GeneralSettings = {
  church_name: string;
  computer_name: string;
  remote_enabled: boolean;
  output_monitor: string | null;
  auto_open_output: boolean;
  theme: Theme;
  setup_done: boolean;
  /** Mostra a coluna "Ordem do culto" (padrão: escondida). */
  show_service: boolean;
  /** Como o texto aparece no telão (Configurações › Texto e slides). */
  text: TextStyle;
  /** Slide vazio no fim de cada música. */
  song_blank_end: boolean;
  /** Vídeo que não repete fica no último quadro ao terminar. */
  video_end_hold: boolean;
  /** Vídeo importado em formato pesado é convertido sozinho. */
  auto_convert: boolean;
  keep_phone_media: boolean;
  /** Fechar a janela deixa o Lumen na bandeja (perto do relógio) em vez de sair. */
  close_to_tray: boolean;
  /** Com o Lumen aberto, a tela do computador não apaga sozinha. */
  keep_screen_on: boolean;
  /** Com o Lumen aberto, o computador não suspende nem hiberna sozinho. */
  keep_awake: boolean;
  /** A contagem que zerou sai do telão sozinha 10 s depois. */
  countdown_auto_off: boolean;
  remote: RemoteSettings;
  network: NetworkSettings;
  backup: BackupSettings;
  controls: Controls;
  log_level: LogLevel;
  /** Modo de depuração: anota tudo para o relatório de erro. */
  debug_mode: boolean;
  /** Por onde sai o som (`name` de um `AudioDevice`); null = o padrão do sistema. */
  audio_device: string | null;
  /** Saída do técnico: o som do Visualizar; null = sem som. */
  tech_device: string | null;
  /** Saídas a mais, para onde vai cada som e os volumes (tela de Som, `mixer.ts`). */
  sound: SoundSettings;
  /** Começo suave do vídeo e da música, em ms (0 = na hora). */
  sound_fade_ms: number;
  /** Quiz pelo celular pela internet (link público ao começar). Desligado = só a rede local. */
  quiz_public: boolean;
  /** Sons do quiz no telão. */
  quiz_sound: boolean;
  /** Volume dos sons do quiz, 0 a 100. */
  quiz_volume: number;
  /** Barra de status embaixo da janela do operador. */
  status_bar: boolean;
  /** Com o telão aberto no projetor, o mouse não passa para lá (Linux com X11 e Windows). */
  keep_mouse_out: boolean;
};

// Espelho de crates/lumen-core/src/style.rs e settings.rs (padrões em settings.ts).
export type TextPreset = "standard" | "big_room" | "small_room" | "broadcast" | "high_contrast" | "custom";
export type TextSize = "auto" | "small" | "medium" | "large";
export type TextWeight = "normal" | "semibold" | "bold";
export type TextAlign = "left" | "center" | "right";
export type TextPosition = "top" | "middle" | "bottom";
export type TextStyle = {
  preset: TextPreset;
  font: string;
  size: TextSize;
  weight: TextWeight;
  shadow: boolean;
  align: TextAlign;
  position: TextPosition;
  /** 0 = livre. */
  max_lines: number;
  /** Versículo que passa disso é dividido em até 3 partes; 0 = sempre inteiro. */
  bible_max_lines: number;
  show_reference: boolean;
  show_song_info: boolean;
  contrast: boolean;
  /** Imagem atrás dos versículos (arquivo da mídia); null = fundo preto liso. */
  bible_background: string | null;
  /** Músicas e textos com fundo próprio (ligado por padrão); desligado, a letra fica sobre o papel de parede. */
  text_background_on: boolean;
  /** Imagem atrás das músicas e textos (arquivo da mídia); null = fundo preto liso. */
  text_background: string | null;
};
export type Role = "admin" | "operator" | "musician" | "preacher" | "display" | "camera";
/** `remote`: o controle pelo navegador (iPhone), com o QR em SVG. */
export type ServerInfo = { port: number | null; ip: string | null; remote: string | null; remote_qr: string | null };
export type RemoteSettings = {
  allow_upload: boolean;
  control_others: boolean;
  notify_sender: boolean;
  project_without_approval: boolean;
  /** 0 = sempre. */
  keep_days: number;
  default_role: Role;
  /** Como a câmera do celular vai pelo Wi-Fi. */
  camera_link: "srt" | "webrtc";
  /** O que "Apagar a tela" faz no celular filmando. */
  screen_off: "dim" | "lock";
};
export type NetworkSettings = { port: number; mdns: boolean; interface: string | null };
export type BackupSettings = { auto: boolean; dir: string | null; keep: number; include_media: boolean };
export type MidiBinding = { message: string; action: string };
export type Controls = { keys: Record<string, string>; midi: MidiBinding[]; midi_device: string | null };
export type LogLevel = "errors" | "normal" | "verbose";
export type Pending = { id: string; device: string; label: string; command: Command; at_ms: number };

/** Recebe mudanças nas configurações gerais. */
/** Lista de Bíblias mudou (instalação inicial, importação, remoção). */
/** "Abrir ao ligar o computador" mudou (pelo menu da bandeja). */
export async function onAutostart(cb: (on: boolean) => void) {
  if (inTauri) await listen<boolean>("autostart", (e) => cb(e.payload));
}

/** Link público do quiz: estado do túnel (o QR dos telões muda junto). */
export type TunnelStatus = { state: "off" | "starting" | "on" | "error"; url: string | null; error: string | null };
export async function onQuizTunnel(cb: (s: TunnelStatus) => void) {
  if (inTauri) await listen<TunnelStatus>("quiz_tunnel", (e) => cb(e.payload));
}

export async function onBibles(cb: () => void) {
  if (inTauri) await listen("bibles", () => cb());
}

export async function onGeneral(cb: (g: GeneralSettings) => void) {
  if (inTauri) await listen<GeneralSettings>("general", (e) => cb(e.payload));
  else if (inNet) net.on("general", cb);
  else mock.onGeneral(cb);
}

/** Recebe mudanças no perfil de desempenho (feitas em qualquer janela). */
export async function onPerf(cb: (p: PerfSettings) => void) {
  if (inTauri) await listen<PerfSettings>("perf", (e) => cb(e.payload));
  else if (inNet) net.on("perf", cb);
  else mock.onPerf(cb);
}

/** Recebe cada novo estado ao vivo. */
export async function onState(cb: (s: LiveState) => void) {
  if (inTauri) await listen<LiveState>("state", (e) => cb(e.payload));
  else if (inNet) net.on("state", cb);
  else mock.onState(cb);
}

export type FooterKind = "other" | "reference" | "song_info";
/** Linha da cifra: acordes posicionados sobre a letra (`text` vazio = só acordes ou tablatura). */
export type ChordRow = { chords: string; text: string };
export type Slide = { label: string; text: string; footer?: string; image?: string; footer_kind?: FooterKind; chords?: ChordRow[] };
/** Tom e andamento de uma música no culto. `play_key` vazio = tom original. */
export type SongMeta = { key: string; play_key: string; bpm: number; ccli: string };
/** Arquivo convertido, antes de guardar (dá para deixar slides de fora). */
export type Converted = { title: string; slides: Slide[]; ms: number; size: number; tools: string };
/** Apresentação guardada na mídia (PowerPoint/PDF importado aqui ou enviado pelo celular). */
export type Presentation = { id: number; title: string; slides: Slide[]; size_bytes: number; from_phone: boolean; added_at: number };
export type ItemKind = "song" | "bible" | "text" | "image" | "video" | "audio" | "presentation";
export type ServiceItem = {
  id: string;
  kind: ItemKind;
  title: string;
  subtitle: string;
  source?: string;
  slides: Slide[];
  media?: MediaRef;
  song?: SongMeta;
  /** Entrou na hora (projetado direto), não com "Adicionar ao culto": sai da lista num dia novo. */
  adhoc?: boolean;
};
export type MediaKind = "image" | "video" | "audio";
export type MediaRef = { id: number; kind: MediaKind; file: string; thumb: string | null; looped: boolean; duration_ms: number; name?: string; volume?: number | null };
export type Playback = { playing: boolean; position_ms: number; at_ms: number; volume: number; muted: boolean };
export type MediaItem = {
  id: number;
  kind: MediaKind;
  name: string;
  file: string;
  thumb: string | null;
  width: number;
  height: number;
  duration_ms: number;
  size_bytes: number;
  background: boolean;
  looped: boolean;
  /** Formato da imagem do vídeo ("h264", "av1"…); vazio = ainda não visto. */
  codec?: string;
  /** Formato que a placa de vídeo não ajuda a tocar: oferece converter. */
  heavy?: boolean;
  /** Convertido: o arquivo de antes, guardado. */
  original?: string | null;
  /** Volume com que entra no ar (0–100); sem ele, o do controle. */
  volume?: number | null;
};
/** O que a prévia da Mídia está fazendo (`preview.rs`). `ear`: por que tem ou não tem som. */
export type PreviewState = { id: number; playing: boolean; position_ms: number; ended: boolean; ear: "ok" | "unset" | "missing" | "church" };
export type PreviewControl = { type: "play" } | { type: "pause" } | { type: "seek"; ms: number } | { type: "volume"; volume: number };
/** Vídeo sendo convertido: na fila, convertendo ou pronto (espera sair do telão). */
export type Conversion = { id: number; percent: number; step: "waiting" | "running" | "ready" };
export type MediaInfo = { width: number; height: number; duration_ms: number };
export type MediaFilter = "all" | "images" | "videos" | "audios" | "backgrounds";
export type MediaImport = { added: MediaItem[]; skipped: [string, string][] };
export type Cursor = { item: string; slide: number };
export type OutputMode = "normal" | "clear" | "background" | "logo" | "black";
export type Background =
  | { type: "gradient"; from: string; to: string }
  | { type: "color"; color: string }
  | { type: "image"; file: string }
  | { type: "video"; file: string; thumb: string | null };
export type Transition = "cut" | "fade";
export type Camera = { id: string; name: string };
/** Câmera ligada neste computador (webcam, placa de captura). */
/** `device`: chave da fonte (não muda); `path`: onde o aparelho está agora. */
export type LocalCamera = { device: string; path: string; name: string; id: string; on: boolean };
/** Tela inteira ou janela deste computador que dá para capturar (`screencap.rs`). */
export type ScreenSource = { key: string; kind: "screen" | "window"; name: string; detail: string; id: string; on: boolean };
/** `note`: por que não dá para capturar aqui (Wayland, por exemplo). */
export type ScreenSources = { list: ScreenSource[]; note: string | null };
/** Página do navegador embutido (`browser.rs`). */
/** Fonte guardada esperando voltar (janela de programa fechado, câmera desconectada). */
/** `note`: por que a webcam não está no ar ("desconectada", em uso por outro programa). */
export type WaitingSource = { device: string; name: string; camera: string; note: string | null };
export type BrowserDef = { id: string; name: string; url: string; muted: boolean; /** 0–100 (mixer). */ volume: number };
export type BrowserPageState = { url: string; title: string; loading: boolean; can_back: boolean; can_forward: boolean; audible: boolean; video_only: boolean };
/** `camera`: id da câmera no estado ao vivo; `state` só quando ligada. */
export type BrowserInfo = BrowserDef & { camera: string; on: boolean; /** No ar: só então o som toca (como no OBS). */ air: boolean; state: BrowserPageState | null };
/** `available`: o Electron veio junto deste Lumen. */
export type BrowserList = { available: boolean; note: string | null; sources: BrowserInfo[] };
export type MouseBtn = "left" | "middle" | "right";
/** O que dá para fazer onde o botão direito foi apertado na página. */
export type BrowserMenu = { id: string; link: string; editable: boolean; selected: boolean; can: { cut: boolean; copy: boolean; paste: boolean } };
/** Mouse e teclado da prévia do navegador (x e y de 0 a 1; `held` é o botão apertado ao mover). */
export type BrowserInput =
  | { type: "move" | "down" | "up" | "leave"; x: number; y: number; button?: MouseBtn; clicks?: number; held?: MouseBtn; mods?: string[] }
  | { type: "wheel"; x: number; y: number; dx: number; dy: number; mods?: string[] }
  | { type: "key"; key: string; text?: string; mods?: string[] };
/** App Android que este computador distribui (QR para instalar). */
export type AndroidApp = { version_name: string; version_code: number; size: number; url: string | null; qr: string | null };

export type LiveState = {
  revision: number;
  service: { name: string; items: ServiceItem[] };
  preview: Cursor | null;
  live: Cursor | null;
  preview_slide: Slide | null;
  live_slide: Slide | null;
  preview_media: MediaRef | null;
  /** Nível 1: foto/vídeo no ar. */
  live_media: MediaRef | null;
  live_media_item: string | null;
  playback: Playback;
  /** Vídeo ou música que vem do celular: quanto já chegou (milésimos) e se está esperando. */
  phone_load?: { file: string; loaded: number | null; waiting: boolean }[];
  /** Música tocando (só som). */
  live_audio: MediaRef | null;
  live_audio_item: string | null;
  audio_playback: Playback;
  /** Câmeras de celular conectadas agora. */
  cameras: Camera[];
  /** Câmera no ar (nível 1, no lugar da foto/vídeo). */
  live_camera: string | null;
  /** Cenas das saídas que seguem as cenas. */
  scene_set: SceneSet;
  buses: Bus[];
  interactive: Interactive;
  mode: OutputMode;
  /** Nível 0. */
  wallpaper: Background;
  /** Última versão da Bíblia escolhida (sigla); vazio = a primeira instalada. */
  bible_version?: string;
  transition: Transition;
  transition_ms: number;
  stage: Stage;
  /** Pedidos de celulares esperando aprovação. */
  pending?: Pending[];
  /** Camadas do telão de baixo para cima: a última colocada fica por cima (`stack.ts`). */
  stack?: Layer[];
};

/** Um aparelho de som (alto-falante, HDMI, placa de som), como a libmpv lista. */
export type AudioDevice = { name: string; description: string };

/** O que pode cobrir o resto no telão (pilha dinâmica). */
export type Layer = "media" | "text" | "interactive";

export type Timer = { running: boolean; elapsed_ms: number; at_ms: number; goal_ms: number };
export type Stage = {
  message: { text: string; at_ms: number } | null;
  preach: Timer;
  service_started_ms: number | null;
  stats: { slides: number; songs: number; verses: number; videos: number; worship_ms: number; worship_since: number | null };
};
export const timerElapsed = (t: Timer, at = now()) => t.elapsed_ms + (t.running ? Math.max(0, at - t.at_ms) : 0);

export type OutputRole = "presentation" | "preacher" | "technical";
export type OutputConfig = {
  id: string;
  name: string;
  role: OutputRole;
  monitor: string | null;
  auto_open: boolean;
  layers: { media: boolean; text: boolean; clock: boolean };
  safe_margin: number;
  text_scale: number;
  /** Tela pela rede (TV, celular, outro computador abre no navegador). */
  network: boolean;
  /** Segue as cenas (tela Cenas). */
  scenes: boolean;
  /** Celular no modo tela: tamanho do vídeo (`auto` segue a rede). */
  quality: "auto" | "p720" | "p1080";
};
export type PairedDevice = { token: string; name: string; paired_ms: number; last_ms: number; role?: Role | null };
export type Pairing = { pin: string; require: boolean; devices: PairedDevice[] };
export type NetworkInfo = {
  running: boolean;
  base_url: string | null;
  connected: Record<string, number>;
  /** Celulares recebendo o telão em vídeo: por onde e a altura da imagem. */
  links: Record<string, { path: "cable" | "srt" | "webrtc" | "direct"; height: number }>;
  qr: Record<string, string>;
};
export type Battery = { pct: number; plugged: boolean };
/** Barra de status (`status_info`, a cada 3 s). */
export type StatusInfo = {
  system: SystemStats;
  screens: { id: string; name: string; network: boolean; open: boolean; waiting: boolean; connected: number }[];
  phones: { name: string; role: string }[];
  /** Endereço para os celulares (`null` = controle pelo celular desligado). */
  base_url: string | null;
  /** Transmitindo desde (ms). */
};
export type SystemStats = {
  cpu: number;
  app_ram_mb: number;
  ram_used_pct: number;
  disk_free_gb: number;
  disk_free_pct: number;
  cpu_temp_c: number | null;
  /** Bateria do notebook (`null` = sem bateria). */
  battery: Battery | null;
};

/** Lista de saídas mudou. */
export async function onOutputs(cb: (l: OutputConfig[]) => void) {
  if (inTauri) await listen<OutputConfig[]>("outputs", (e) => cb(e.payload));
  else if (inNet) net.on("outputs", cb);
  else mock.onOutputs(cb);
}
/** Uma janela de saída abriu ou fechou. */
export async function onScreens(cb: () => void) {
  if (inTauri) await listen("screens", () => cb());
  else if (!inNet) mock.onScreens(cb);
}

export type Song = { id: number; title: string; artist: string; key: string; ccli: string; lyrics: string; bpm: number };
export type SongSummary = { id: number; title: string; artist: string; key: string };
export type BibleVersion = { abbrev: string; name: string; copyright: string; builtin: boolean };
export type ImportedBible = { abbrev: string; name: string; verses: number };
export type Verse = { book: number; chapter: number; verse: number; text: string };
export type BibleLookup = {
  display: string;
  book: number;
  book_name: string;
  chapter: number;
  chapters: number;
  verse_start: number | null;
  verse_end: number | null;
  verses: Verse[];
};
export type MonitorInfo = { index: number; name: string; width: number; height: number; primary: boolean };

export type Command =
  /** `adhoc`: projetado na hora (sai do culto num dia novo); sem ele, "Adicionar ao culto". */
  | { type: "add_song"; song_id: number; adhoc?: boolean }
  | { type: "add_bible"; reference: string; version: string }
  /** Apresentação da mídia no telão (entra no culto ou reaproveita a que já está lá). */
  | { type: "show_presentation"; id: number; slide?: number; preview?: boolean }
  /** Projeta na hora: o capítulo entra no culto (ou é reaproveitado) e o versículo vai ao ar. */
  | { type: "show_bible"; reference: string; version: string; preview?: boolean }
  | { type: "add_text"; title: string; text: string }
  | { type: "refresh_song"; song_id: number }
  | { type: "refresh_bible" }
  | { type: "set_song_key"; item: string; key: string }
  | { type: "remove_item"; item: string }
  | { type: "move_item"; item: string; to: number }
  | { type: "clear_service" }
  | { type: "set_service_name"; name: string }
  | { type: "preview"; item: string; slide: number }
  | { type: "go_live"; item: string; slide: number }
  | { type: "preview_to_live" }
  | { type: "next" }
  | { type: "prev" }
  | { type: "set_mode"; mode: OutputMode }
  | { type: "toggle_mode"; mode: OutputMode }
  | { type: "set_wallpaper"; wallpaper: Background }
  | { type: "set_media_layer"; media_id: number; sound?: boolean }
  | { type: "show_remote"; kind?: MediaKind; source: string; name: string; duration_ms?: number }
  | { type: "clear_text" }
  | { type: "clear_media" }
  | { type: "show_camera"; id: string }
  | { type: "hide_camera" }
  | { type: "stop_audio" }
  /** O relógio: o vídeo e a música que chegaram ao fim saem do ar (hold = o vídeo fica). */
  | { type: "media_ended"; hold?: boolean }
  | { type: "clear_live" }
  | { type: "set_transition"; transition: Transition; ms: number }
  | { type: "set_bible_version"; version: string }
  | { type: "add_media"; media_id: number; adhoc?: boolean }
  | { type: "media_play"; audio?: boolean }
  | { type: "media_pause"; audio?: boolean }
  | { type: "media_seek"; ms: number; audio?: boolean }
  | { type: "media_volume"; volume: number; audio?: boolean }
  | { type: "media_mute"; muted: boolean; audio?: boolean }
  | { type: "set_item_loop"; item: string; looped: boolean }
  | { type: "set_item_volume"; item: string; volume: number | null }
  | { type: "stage_message"; text: string }
  | { type: "clear_stage_message" }
  | { type: "preach_start" }
  | { type: "preach_pause" }
  | { type: "preach_reset" }
  | { type: "set_preach_goal"; minutes: number }
  | { type: "reset_service_clock" }
  | { type: "approve_pending"; id: string }
  | { type: "reject_pending"; id: string }
  | SceneCommand
  | InteractiveCommand
  | { type: "add_presentation"; title: string; slides: Slide[] };

/** Biblioteca de mídia mudou. */
export async function onMedia(cb: () => void) {
  if (inTauri) await listen("media", () => cb());
  else if (!inNet) mock.onMedia(cb);
}

/** Andamento das conversões de vídeo. */
export async function onConversions(cb: (l: Conversion[]) => void) {
  if (inTauri) await listen<Conversion[]>("conversions", (e) => cb(e.payload));
  else if (!inNet) mock.onConversions(cb);
}

/** O Visualizar da Mídia andou, parou ou ficou sem som. Devolve como parar de ouvir. */
export async function onPreview(cb: (s: PreviewState) => void): Promise<() => void> {
  return inTauri ? listen<PreviewState>("preview", (e) => cb(e.payload)) : () => {};
}

/** A lista de apresentações mudou (importou, apagou, chegou do celular). */
export async function onPresentations(cb: () => void) {
  if (inTauri) await listen("presentations", () => cb());
  else if (!inNet) mock.onPresentations(cb);
}

/** Chegou um arquivo enviado pelo celular (falta a miniatura). */
export async function onMediaUploaded(cb: (m: MediaItem) => void) {
  if (inTauri) await listen<MediaItem>("media_uploaded", (e) => cb(e.payload));
}

/**
 * Endereço para assistir a câmera de um celular. No computador, o servidor
 * de rede deste mesmo computador; numa tela pela rede, o computador de onde
 * ela veio. `fps` limita os quadros por segundo. `null` sem servidor (controle pelo celular desligado ou demonstração).
 */
export async function cameraSocketUrl(id: string, fps: number | null = null): Promise<string | null> {
  const q = `/camera/watch?id=${encodeURIComponent(id)}${fps ? `&fps=${fps}` : ""}`;
  if (inNet) return `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}${q}`;
  return localSocketUrl(q);
}

/** Endereço da cópia de um telão aberto neste computador (a prévia da janela). */
export const screenSocketUrl = (id: string) => localSocketUrl(`/screen/watch?id=${encodeURIComponent(id)}`);

async function localSocketUrl(path: string): Promise<string | null> {
  if (!inTauri) return null;
  const port = await invoke<number | null>("server_port").catch(() => null);
  return port ? `ws://127.0.0.1:${port}${path}` : null;
}

export const api = {
  mediaFolder: () => invoke<string>("media_folder"),
  mediaExtensions: () => invoke<[string[], string[], string[]]>("media_extensions"),
  listMedia: (filter: MediaFilter, query: string) => invoke<MediaItem[]>("list_media", { filter, query }),
  importMedia: (paths: string[], background: boolean) => invoke<MediaImport>("import_media", { paths, background }),
  /** Fundo pronto da Bíblia (backgrounds.ts): entra na Mídia e volta a imagem. */
  builtinBackground: (id: string) => invoke<MediaItem>("builtin_background", { id }),
  setMediaInfo: (id: number, info: MediaInfo) => invoke<void>("set_media_info", { id, info }),
  saveMediaThumb: (id: number, jpeg: number[]) => invoke<void>("save_media_thumb", { id, jpeg }),
  /** Vídeos sem miniatura ou com ela toda preta (para refazer). */
  blackVideoThumbs: () => invoke<number[]>("black_video_thumbs"),
  renameMedia: (id: number, name: string) => invoke<void>("rename_media", { id, name }),
  setMediaFlags: (id: number, background: boolean, looped: boolean) =>
    invoke<void>("set_media_flags", { id, background, looped }),
  /** Volume com que entra no ar (null = o do controle). */
  setMediaVolume: (id: number, volume: number | null) => invoke<void>("set_media_volume", { id, volume }),
  previewOpen: (id: number, volume: number) => invoke<void>("preview_open", { id, volume }),
  previewControl: (control: PreviewControl) => invoke<void>("preview_control", { control }),
  /** Quadro novo em JPEG (vazio = nenhum). */
  previewFrame: () => invoke<ArrayBuffer>("preview_frame"),
  previewClose: () => invoke<void>("preview_close"),
  deleteMedia: (id: number) => invoke<void>("delete_media", { id }),
  conversions: () => invoke<Conversion[]>("conversions"),
  /** Converte o vídeo para H.264 no lugar; o original fica guardado. */
  convertMedia: (id: number) => invoke<void>("convert_media", { id }),
  cancelConversion: (id: number) => invoke<void>("cancel_conversion", { id }),
  restoreOriginal: (id: number) => invoke<void>("restore_original", { id }),
  deleteOriginal: (id: number) => invoke<void>("delete_original", { id }),
  getState: () => invoke<LiveState>("get_state"),
  importPresentation: (path: string, mode: "image" | "text") => invoke<Converted>("import_presentation", { path, mode }),
  /** `all`: o que a conversão gerou; `slides`: o que fica (as imagens do resto são apagadas). */
  savePresentation: (title: string, all: Slide[], slides: Slide[], size: number) =>
    invoke<Presentation>("save_presentation", { title, all, slides, size }),
  discardPresentation: (slides: Slide[]) => invoke<void>("discard_presentation", { slides }),
  listPresentations: (query: string) => invoke<Presentation[]>("list_presentations", { query }),
  renamePresentation: (id: number, title: string) => invoke<void>("rename_presentation", { id, title }),
  deletePresentation: (id: number) => invoke<void>("delete_presentation", { id }),
  quizLink: () => invoke<{ url: string | null; qr: string | null }>("quiz_link"),
  /** Liga ou desliga o link público do quiz (túnel da Cloudflare). */
  quizTunnel: (on: boolean) => invoke<TunnelStatus>("quiz_tunnel", { on }),
  quizTunnelStatus: () => invoke<TunnelStatus>("quiz_tunnel_status"),
  apply: (cmd: Command) => invoke<void>("apply", { cmd }),
  searchSongs: (query: string) => invoke<SongSummary[]>("search_songs", { query }),
  getSong: (id: number) => invoke<Song>("get_song", { id }),
  saveSong: (song: Song) => invoke<number>("save_song", { song }),
  deleteSong: (id: number) => invoke<void>("delete_song", { id }),
  bibleVersions: () => invoke<BibleVersion[]>("bible_versions"),
  /** Abrir ao ligar o computador (Linux e Windows): o estado vem do sistema. */
  // Central de notificações (só no app; na demonstração fica tudo na tela).
  listNotices: () => (inTauri ? invoke<Notice[]>("notices_list") : Promise.resolve([] as Notice[])),
  readNotices: () => (inTauri ? invoke<void>("notices_read") : Promise.resolve()),
  clearNotices: () => (inTauri ? invoke<void>("notices_clear") : Promise.resolve()),
  addNotice: (level: NoticeLevel, kind: string, title: string, body = "") =>
    inTauri ? invoke<void>("notice_add", { level, kind, title, body }) : Promise.resolve(),
  // Launcher: vigia quedas, instala o AppImage no computador e atualiza.
  launcherInfo: () =>
    inTauri
      ? invoke<LauncherInfo>("launcher_info")
      : Promise.resolve<LauncherInfo>({ supervised: false, install: { state: "none", path: "", installed: "" }, update: NO_UPDATE }),
  launcherInstall: () => invoke<Install>("launcher_install"),
  /** Depois de instalar: fecha este e abre o programa instalado. */
  launcherSwitch: () => invoke<void>("launcher_switch"),
  launcherDecline: () => invoke<Install>("launcher_decline"),
  launcherUninstall: () => invoke<Install>("launcher_uninstall"),
  /** Procurar atualização agora (a resposta vem por `onLauncher`). */
  launcherCheck: () => invoke<void>("launcher_check"),
  launcherDownload: () => invoke<void>("launcher_download"),
  launcherSkip: () => invoke<void>("launcher_skip"),
  /** Fecha agora e abre já na versão baixada. */
  launcherRestart: () => invoke<void>("launcher_restart"),
  launcherAuto: (on: boolean) => invoke<void>("launcher_auto", { on }),
  autostartEnabled: () => invoke<boolean>("autostart_enabled"),
  setAutostart: (on: boolean) => invoke<boolean>("set_autostart", { on }),
  /** O ícone da bandeja tem onde aparecer (no GNOME, só com a extensão AppIndicator). */
  trayVisible: () => invoke<boolean>("tray_visible"),
  /** Anotação da tela no lumen.log (debug.ts). */
  uiLog: (level: string, message: string) => invoke<void>("ui_log", { level, message }),
  uiRecovery: () => invoke<{ safe: boolean }>("ui_recovery"),
  uiAlive: () => invoke<void>("ui_alive"),
  /** Relatório de erro: grava um .txt na pasta de registro e devolve o texto. */
  bugReport: (note: string) => invoke<{ path: string; text: string }>("bug_report", { note }),
  openReportsFolder: () => invoke<void>("open_reports_folder"),
  /** Saída de som: se o programa toca o som (libmpv) e os aparelhos. */
  soundInfo: () => invoke<{ available: boolean; devices: AudioDevice[] }>("sound_info"),
  /** Bipe numa saída da tela de Som (sem `out`, na da igreja). */
  soundTest: (out?: string) => invoke<void>("sound_test", { out: out ?? null }),
  /** Medidores: vídeo, música, quiz, navegador e Visualizar, de 0 a 1. */
  /** O som dos programas do computador (tela de Som). */
  soundPrograms: () => invoke<ComputerInfo>("sound_programs"),
  soundLevels: () => invoke<number[]>("sound_levels"),
  bibleBooks: () => invoke<[number, string][]>("bible_books"),
  bibleLookup: (reference: string, version: string) => invoke<BibleLookup>("bible_lookup", { reference, version }),
  /** JSON (uma versão: precisa de sigla e nome) ou SQL (todas as versões do arquivo). */
  importBible: (path: string, abbrev: string, name: string) =>
    invoke<ImportedBible[]>("import_bible", { path, abbrev, name }),
  deleteBible: (abbrev: string) => invoke<void>("delete_bible", { abbrev }),
  monitors: () => invoke<MonitorInfo[]>("monitors"),
  openOutput: (monitor: number | null) => invoke<boolean>("open_output", { monitor }),
  closeOutput: () => invoke<void>("close_output"),
  getOutputs: () => invoke<OutputConfig[]>("get_outputs"),
  setOutputs: (list: OutputConfig[]) => invoke<OutputConfig[]>("set_outputs", { list }),
  openScreens: () => invoke<string[]>("open_screens"),
  openScreen: (id: string) => invoke<boolean>("open_screen", { id }),
  closeScreen: (id: string) => invoke<void>("close_screen", { id }),
  identifyMonitors: () => invoke<void>("identify_monitors"),
  systemStats: () => invoke<SystemStats>("system_stats"),
  statusInfo: () => invoke<StatusInfo>("status_info"),
  getPairing: () => invoke<Pairing>("get_pairing"),
  newPin: () => invoke<Pairing>("new_pin"),
  setPairingRequired: (required: boolean) => invoke<Pairing>("set_pairing_required", { required }),
  removeDevice: (token: string) => invoke<Pairing>("remove_device", { token }),
  networkInfo: () => invoke<NetworkInfo>("network_info"),
  localCameras: () => invoke<LocalCamera[]>("local_cameras"),
  setLocalCamera: (device: string, name: string, on: boolean) => invoke<void>("set_local_camera", { device, name, on }),
  screenSources: () => invoke<ScreenSources>("screen_sources"),
  setScreenSource: (key: string, name: string, on: boolean) => invoke<void>("set_screen_source", { key, name, on }),
  waitingSources: () => invoke<WaitingSource[]>("waiting_sources"),
  forgetSource: (device: string) => invoke<void>("forget_source", { device }),
  /** Miniatura (endereço de imagem) de uma tela ou janela; null se não deu. */
  screenThumb: async (key: string): Promise<string | null> => {
    if (!inTauri) return null;
    try {
      const buf = await invoke<ArrayBuffer>("screen_thumb", { key });
      return URL.createObjectURL(new Blob([buf], { type: "image/jpeg" }));
    } catch {
      return null;
    }
  },
  browserList: () => invoke<BrowserList>("browser_list"),
  browserSave: (def: BrowserDef) => invoke<BrowserInfo>("browser_save", { def }),
  browserRemove: (id: string) => invoke<void>("browser_remove", { id }),
  browserSetOn: (id: string, on: boolean) => invoke<void>("browser_set_on", { id, on }),
  /** `nav` (com `url`), `back`, `forward`, `reload`, `video` (só o vídeo) e `mute` (com `muted`). */
  browserControl: (id: string, op: "nav" | "back" | "forward" | "reload" | "video" | "mute", extra?: { url?: string; muted?: boolean }) =>
    invoke<void>("browser_control", { id, op, url: extra?.url ?? null, muted: extra?.muted ?? null }),
  browserInput: (id: string, ev: BrowserInput) => invoke<void>("browser_input", { id, ev }),
  /** Copiar, colar e as outras opções do botão direito na página. */
  browserEdit: (id: string, what: "cut" | "copy" | "paste" | "all" | "undo" | "link", text?: string) =>
    invoke<void>("browser_edit", { id, what, text: text ?? null }),
  /** Volume (0–100) e mudo da página (mixer). */
  browserAudio: (id: string, a: { volume?: number; muted?: boolean }) =>
    invoke<void>("browser_audio", { id, volume: a.volume ?? null, muted: a.muted ?? null }),
  androidApp: () => invoke<AndroidApp | null>("android_app"),
  serverInfo: () => invoke<ServerInfo>("server_info"),
  getGeneral: () => invoke<GeneralSettings>("get_general"),
  setGeneral: (settings: GeneralSettings) => invoke<void>("set_general", { settings }),
  detectHardware: (webgl: string | null) => invoke<Recommendation>("detect_hardware", { webgl }),
  getPerf: () => invoke<PerfSettings | null>("get_perf"),
  setPerf: (settings: PerfSettings) => invoke<void>("set_perf", { settings }),
  setDeviceRole: (token: string, role: Role | null) => invoke<Pairing>("set_device_role", { token, role }),
  networkInterfaces: () => invoke<{ name: string; ip: string }[]>("network_interfaces"),
  openLogsFolder: () => invoke<void>("open_logs_folder"),
  openMediaFolder: () => invoke<void>("open_media_folder"),
  backupInfo: () => invoke<BackupInfo>("backup_info"),
  backupNow: (dir: string | null, includeMedia: boolean) => invoke<string>("backup_now", { dir, includeMedia }),
  restoreBackup: (path: string) => invoke<void>("restore_backup", { path }),
  saveText: (path: string, contents: string) => invoke<void>("save_text", { path, contents }),
  midiDevices: () => invoke<{ id: string; name: string }[]>("midi_devices"),
};

export type BackupInfo = { dir: string | null; default_dir: string | null; last_ms: number; files: [string, number][] };

/** As páginas do navegador embutido mudaram (ligou, navegou, carregou). */
export async function onBrowser(cb: (l: BrowserList) => void) {
  if (inTauri) await listen<BrowserList>("browser", (e) => cb(e.payload));
}

/** Erro numa página do navegador embutido (não abriu, travou). */
export async function onBrowserError(cb: (e: { id: string; message: string }) => void) {
  if (inTauri) await listen<{ id: string; message: string }>("browser-error", (e) => cb(e.payload));
}
/** O cursor da página mudou (nome do CSS). */
export async function onBrowserCursor(cb: (e: { id: string; cursor: string }) => void) {
  if (inTauri) await listen<{ id: string; cursor: string }>("browser-cursor", (e) => cb(e.payload));
}
/** Botão direito na página. */
export async function onBrowserMenu(cb: (e: BrowserMenu) => void) {
  if (inTauri) await listen<BrowserMenu>("browser-menu", (e) => cb(e.payload));
}

/** Mensagem MIDI do controle (pedaleira, teclado): "note:1:60", "cc:1:64"… */
export async function onMidi(cb: (m: { device: string; message: string }) => void) {
  if (inTauri) await listen<{ device: string; message: string }>("midi", (e) => cb(e.payload));
}

/** Notificação (src-tauri/src/notices.rs): o sino no cabeçalho do operador. */
export type NoticeLevel = "info" | "ok" | "warn" | "error";
export type Notice = {
  id: number;
  at_ms: number;
  level: NoticeLevel;
  /** Assunto, para o ícone: phone, screen, stream, media, crash, error… */
  kind: string;
  title: string;
  body: string;
  read: boolean;
  /** O mesmo aviso repetido em seguida vira um só. */
  count: number;
};

/** Notificação nova (ou a mesma repetida, com o mesmo id). `toast`: mostrar o balão. */
/** Sugestões automáticas (src-tauri/src/suggest.rs). */
export type Suggestion = { id: string; title: string; body: string; action: "scenes" | "perf" | "media"; label: string };
export const listSuggestions = () => (inTauri ? invoke<Suggestion[]>("suggestions_list") : Promise.resolve([]));
export const dismissSuggestion = (id: string) => (inTauri ? invoke<void>("suggestion_dismiss", { id }) : Promise.resolve());
export async function onSuggestions(cb: (list: Suggestion[]) => void) {
  return inTauri ? await listen<Suggestion[]>("suggestions", (e) => cb(e.payload)) : () => {};
}

/** Câmera do celular controlada daqui (crates/lumen-server/src/phone.rs). */
export type PhoneStatus = {
  lenses: { id: string; label: string }[];
  lens: string;
  zoom: number;
  zoom_min: number;
  zoom_max: number;
  has_torch: boolean;
  torch: boolean;
  focus_locked: boolean;
  exposure: number;
  exposure_min: number;
  exposure_max: number;
  white: string;
  quality: string;
  fps_limit: number;
  fps: number;
  kbps: number;
  weak: boolean;
  battery: number | null;
  charging: boolean;
  temp: number | null;
  signal: number | null;
  path: "cable" | "srt" | "webrtc" | "direct" | "";
  paused: boolean;
  dark: boolean;
  screen_locked: boolean;
  lock_problem: "" | "permission" | "camera";
  pinned: boolean;
  quiet: boolean;
  quiet_problem: boolean;
};
export type Phone = { id: string; name: string; status: PhoneStatus | null };
export type PhoneControl = Partial<
  Pick<PhoneStatus, "lens" | "zoom" | "torch" | "exposure" | "white" | "quality" | "fps_limit" | "paused" | "dark" | "quiet">
  & { focus_lock: boolean; focus: [number, number]; pin: boolean }
>;
export const phoneList = () => (inTauri ? invoke<Phone[]>("phone_list") : Promise.resolve([]));
export const phoneControl = (id: string, order: PhoneControl) =>
  inTauri ? invoke<void>("phone_control", { id, order }) : Promise.resolve();

export async function onNotice(cb: (n: Notice, toast: boolean) => void) {
  if (inTauri) await listen<{ notice: Notice; toast: boolean }>("notice", (e) => cb(e.payload.notice, e.payload.toast));
}

/** Instalação pelo launcher (src/bin/lumen-launcher/install.rs). */
export type InstallState = "none" | "offer" | "upgrade" | "declined" | "installed";
/** `installed`: versão do programa instalado ("" se não se sabe). */
export type Install = { state: InstallState; path: string; installed: string };
/** Atualização automática (src/bin/lumen-launcher/update.rs). `off`: não se atualiza por aqui. */
export type UpdateState = "off" | "idle" | "checking" | "latest" | "available" | "downloading" | "ready" | "failed";
export type Update = {
  state: UpdateState;
  version: string;
  notes: string;
  size: number;
  done: number;
  message: string;
  auto: boolean;
  checked_ms: number;
};
export const NO_UPDATE: Update = { state: "off", version: "", notes: "", size: 0, done: 0, message: "", auto: true, checked_ms: 0 };
export type LauncherInfo = { supervised: boolean; install: Install; update: Update };

export async function onLauncher(cb: (i: LauncherInfo) => void) {
  if (inTauri) await listen<LauncherInfo>("launcher", (e) => cb(e.payload));
}
