// Núcleo simulado para abrir a interface no navegador comum (npm run dev),
// sem o Tauri. Serve só para desenvolver e revisar telas: o comportamento
// de verdade está em crates/lumen-core (Rust).
import type { Command, GeneralSettings, LiveState, MediaFilter, MediaItem, MediaKind, OutputConfig, ServiceItem, Slide, Song, SongSummary } from "./api";
import { DEFAULT_GENERAL, normalizeGeneral } from "./settings";
import { applySceneCommand, defaultSceneSet, fillSlots, runAutos } from "./scenes";
import { applyInteractive, emptyInteractive } from "./interactive";
import { timerElapsed } from "./api";
import { classifyGpu, recommend, type PerfSettings } from "./perf";
import { guessKey, keyRoot, semitones, songSlides, transposeRows, usesFlats } from "./chords";

const songs: Song[] = [
  {
    id: 1, title: "Música de exemplo", artist: "Lumen", key: "", ccli: "", bpm: 0,
    lyrics: "[Verso 1]\nEsta é uma letra de exemplo\npara você testar o Lumen\n\nCada linha em branco\ncria um novo slide\n\n[Coro]\nAperte a seta para a direita\npara avançar o slide\n\nF1 esconde o texto\nF4 deixa a tela preta\n\n[Final]\nEdite ou apague esta música\nquando quiser",
  },
  {
    id: 2, title: "Como escrever letras", artist: "Lumen", key: "", ccli: "", bpm: 0,
    lyrics: "[Seções]\nEscreva o nome da seção entre colchetes\ncomo [Verso 1], [Coro] ou [Ponte]\n\n[Slides]\nUma linha em branco\ncomeça um novo slide\n\nBlocos com mais de quatro linhas\nsão divididos sozinhos",
  },
  {
    id: 3, title: "Como escrever cifras", artist: "Lumen", key: "D", ccli: "", bpm: 72,
    lyrics: "[Intro] D  G  A\n\n[Acordes]\nD                 G\nEscreva os acordes na linha de cima\n     Bm            A\ne a letra logo embaixo\n\n[No telão]\nD              G\nNo telão só aparece a letra\nEm               A\nos músicos veem a cifra\n\n[Tom]\nD              G\nMude o tom na aba Acordes\n       Bm          A\nsem escrever tudo de novo\n\n[Outro jeito]\n[D]Acordes entre col[G]chetes\n[A]no meio da letra também [D]valem",
  },
];

/** Configurações salvas do modo demonstração. */
function demoGeneral(): GeneralSettings {
  return normalizeGeneral(JSON.parse(localStorage.getItem("lumen-demo-general") ?? "{}"));
}

const toSlides = (lyrics: string, withChords = true): Slide[] => songSlides(lyrics, demoGeneral().text.max_lines, withChords);

/** Mesmo que `in_key` do núcleo: a cifra parte sempre do tom original. */
function inKey(fresh: ServiceItem, playKey: string): Pick<ServiceItem, "slides" | "song"> {
  const meta = { ...fresh.song!, play_key: "" };
  const semis = semitones(meta.key, playKey);
  if (!playKey || (semis === 0 && keyRoot(meta.key) !== null)) return { slides: fresh.slides, song: meta };
  meta.play_key = playKey;
  const flats = usesFlats(playKey);
  return { slides: fresh.slides.map((s) => (s.chords ? { ...s, chords: transposeRows(s.chords, semis, flats) } : s)), song: meta };
}

const uid = () => crypto.randomUUID();

let state: LiveState = {
  revision: 0,
  service: { name: "Culto de demonstração", items: [] },
  preview: null, live: null, preview_slide: null, live_slide: null,
  preview_media: null, live_media: null, live_media_item: null,
  playback: { playing: false, position_ms: 0, at_ms: 0, volume: 100, muted: false },
  live_audio: null, live_audio_item: null,
  audio_playback: { playing: false, position_ms: 0, at_ms: 0, volume: 100, muted: false },
  // Na demonstração há um celular "conectado" (sem imagem de verdade).
  cameras: [{ id: "demo", name: "Celular (demonstração)" }],
  live_camera: null,
  scene_set: JSON.parse(localStorage.getItem("lumen-demo-scenes") ?? "null") ?? defaultSceneSet(),
  buses: [],
  interactive: emptyInteractive(),
  mode: "normal",
  wallpaper: JSON.parse(localStorage.getItem("lumen-demo-wallpaper") ?? "null") ?? { type: "gradient", from: "#141B3A", to: "#3B1F52" },
  transition: "fade", transition_ms: 300, alert: null,
  stage: {
    message: null,
    preach: { running: false, elapsed_ms: 0, at_ms: 0, goal_ms: 40 * 60000 },
    service_started_ms: null,
    stats: { slides: 0, songs: 0, verses: 0, videos: 0, alerts: 0, worship_ms: 0, worship_since: null },
  },
};

fillSlots(state);

// ---------- Saídas (modo demonstração) ----------
const OUTPUTS_KEY = "lumen-demo-outputs";
const outputListeners = new Set<(l: OutputConfig[]) => void>();
const screenListeners = new Set<() => void>();
const openWins = new Map<string, Window>();
const defaultMain: OutputConfig = {
  id: "main", name: "Telão principal", role: "presentation", monitor: null, auto_open: true,
  layers: { media: true, text: true, alerts: true, clock: false }, safe_margin: 0, text_scale: 100, network: false, scenes: false, transparent: false,
};
function loadOutputs(): OutputConfig[] {
  const l: OutputConfig[] = JSON.parse(localStorage.getItem(OUTPUTS_KEY) ?? "[]");
  return l.some((o) => o.id === "main") ? l : [defaultMain, ...l];
}
function screensChanged() {
  screenListeners.forEach((l) => l());
}
setInterval(() => {
  for (const [id, w] of openWins) if (w.closed) { openWins.delete(id); screensChanged(); }
}, 1000);

const listeners = new Set<(s: LiveState) => void>();
const perfListeners = new Set<(p: PerfSettings) => void>();
const PERF_KEY = "lumen-demo-perf";
const GENERAL_KEY = "lumen-demo-general";
const generalListeners = new Set<(g: GeneralSettings) => void>();
const defaultGeneral: GeneralSettings = { ...DEFAULT_GENERAL, computer_name: "Computador da igreja" };
const channel = typeof BroadcastChannel !== "undefined" ? new BroadcastChannel("lumen-mock") : null;
// Janelas do modo demonstração (operador e telão) conversam por aqui.
const isOutputWindow = typeof location !== "undefined" && location.hash.startsWith("#/output");
channel?.addEventListener("message", (e) => {
  const msg = e.data as
    | { kind: "state"; state: LiveState }
    | { kind: "hello" }
    | { kind: "perf"; perf: PerfSettings }
    | { kind: "general"; general: GeneralSettings };
  if (msg.kind === "general") {
    generalListeners.forEach((l) => l(msg.general));
    return;
  }
  if (msg.kind === "perf") {
    perfListeners.forEach((l) => l(msg.perf));
    return;
  }
  if (msg.kind === "hello") {
    if (!isOutputWindow) channel.postMessage({ kind: "state", state });
    return;
  }
  state = msg.state;
  listeners.forEach((l) => l(state));
});
if (isOutputWindow) channel?.postMessage({ kind: "hello" });

function publish() {
  const find = (c: LiveState["live"]) => {
    const it = c && state.service.items.find((i) => i.id === c.item);
    return it && it.slides[c!.slide] ? it.slides[c!.slide] : null;
  };
  state.live_slide = find(state.live);
  if (!state.live_slide) state.live = null;
  state.preview_slide = find(state.preview);
  if (!state.preview_slide) state.preview = null;
  const media = (c: LiveState["live"]) => (c && state.service.items.find((i) => i.id === c.item)?.media) || null;
  if (!state.live_media) state.playback.playing = false;
  if (!state.live_audio) state.audio_playback.playing = false;
  state.preview_media = media(state.preview);
  // Tempo de louvor: letra de música no ar.
  const singing = !!state.live && state.service.items.find((i) => i.id === state.live!.item)?.kind === "song";
  const ws = state.stage.stats;
  if (singing && ws.worship_since == null) ws.worship_since = Date.now();
  if (!singing && ws.worship_since != null) { ws.worship_ms += Date.now() - ws.worship_since; ws.worship_since = null; }
  fillSlots(state);
  state.revision++;
  state = structuredClone(state);
  listeners.forEach((l) => l(state));
  channel?.postMessage({ kind: "state", state });
}

function songItem(id: number): ServiceItem {
  const s = songs.find((x) => x.id === id);
  if (!s) throw new Error("música não encontrada");
  const slides = toSlides(s.lyrics);
  const g = demoGeneral();
  const info = [s.title.trim(), s.artist.trim()].filter(Boolean).join(" · ").toUpperCase();
  if (info && slides.length) {
    for (const i of [0, slides.length - 1]) slides[i] = { ...slides[i], footer: info, footer_kind: "song_info" };
  }
  if (g.song_blank_end && slides.length) slides.push({ label: "Fim", text: "" });
  const key = s.key.trim() || guessKey(slides.flatMap((x) => x.chords ?? [])) || "";
  return {
    id: uid(), kind: "song", title: s.title, subtitle: `${s.artist} · ${slides.length} slides`, source: String(id), slides,
    song: { key, play_key: "", bpm: s.bpm ?? 0, ccli: s.ccli.trim() },
  };
}

// ---------- Mídia (no navegador: arquivos viram endereços blob:) ----------
const mediaLib: MediaItem[] = [];
const mediaListeners = new Set<() => void>();
const mediaChanged = () => mediaListeners.forEach((l) => l());
const fmt = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, "0")}`;

function mediaItem(id: number): ServiceItem {
  const m = mediaLib.find((x) => x.id === id);
  if (!m) throw new Error("mídia não encontrada");
  return {
    id: uid(), kind: m.kind, title: m.name,
    subtitle: m.kind === "video" ? `Vídeo · ${fmt(m.duration_ms)}` : m.kind === "audio" ? `Áudio · ${fmt(m.duration_ms)}` : m.width ? `Imagem · ${m.width}×${m.height}` : "Imagem",
    source: String(m.id),
    slides: [{ label: m.kind === "video" ? "Vídeo" : m.kind === "audio" ? "Música" : "Imagem", text: "" }],
    media: { id: m.id, kind: m.kind, file: m.file, thumb: m.thumb, looped: m.looped, duration_ms: m.duration_ms },
  };
}

// Mesmas regras do núcleo: texto tira a foto/vídeo do culto; vídeo com som e
// música não tocam juntos.
function dropServiceMedia() {
  if (state.live_media_item && !state.live_media?.looped) { state.live_media = null; state.live_media_item = null; }
}
function silenceVideo() {
  const m = state.live_media;
  if (!m || m.kind !== "video" || state.playback.muted) return;
  if (m.looped) state.playback = { ...state.playback, muted: true };
  else { state.live_media = null; state.live_media_item = null; }
}
function pauseOther(audio: boolean) {
  const videoSound = state.live_media?.kind === "video" && !state.playback.muted;
  if (audio && videoSound) silenceVideo();
  else if (!audio && videoSound && state.audio_playback.playing) {
    const p = state.audio_playback, now = Date.now();
    state.audio_playback = { ...p, position_ms: p.position_ms + now - p.at_ms, at_ms: now, playing: false };
  }
}

function goLive(item: ServiceItem, slide: number) {
  const st = state.stage;
  st.service_started_ms ??= Date.now();
  if (item.kind === "video") st.stats.videos++;
  else if (item.kind !== "image" && item.kind !== "audio") {
    if (state.live?.item !== item.id || state.live.slide !== slide) {
      st.stats.slides++;
      if (item.kind === "bible") st.stats.verses++;
    }
    if (item.kind === "song" && state.live?.item !== item.id) st.stats.songs++;
  }
  const idx = state.service.items.indexOf(item);
  const next = state.service.items[idx + 1];
  const nextCursor = next ? { item: next.id, slide: 0 } : null;
  if (item.media && (item.kind === "image" || item.kind === "video")) {
    if (item.kind === "video") { state.live_audio = null; state.live_audio_item = null; }
    state.live_media = item.media;
    state.live_media_item = item.id;
    state.live_camera = null;
    state.playback = { ...state.playback, playing: item.kind === "video", position_ms: 0, at_ms: Date.now(), muted: false };
    state.live = null;
    state.preview = nextCursor;
  } else if (item.media && item.kind === "audio") {
    silenceVideo();
    state.live_audio = item.media;
    state.live_audio_item = item.id;
    state.audio_playback = { ...state.audio_playback, playing: true, position_ms: 0, at_ms: Date.now() };
    state.preview = nextCursor;
    return;
  } else {
    dropServiceMedia();
    state.live_camera = null;
    state.live = { item: item.id, slide };
    state.preview = slide + 1 < item.slides.length ? { item: item.id, slide: slide + 1 } : null;
  }
  if (state.mode !== "black") state.mode = "normal";
}

function apply(cmd: Command) {
  const before = structuredClone(state);
  if (applyInteractive(state.interactive, cmd)) {
    publish();
    return;
  }
  if (applySceneCommand(state, cmd)) {
    localStorage.setItem("lumen-demo-scenes", JSON.stringify(state.scene_set));
    publish();
    return;
  }
  applyOther(cmd);
  runAutos(before, state);
  publish();
}

function applyOther(cmd: Command) {
  const items = state.service.items;
  const get = (id: string) => {
    const it = items.find((i) => i.id === id);
    if (!it) throw new Error("item não encontrado");
    return it;
  };
  switch (cmd.type) {
    case "add_song": items.push(songItem(cmd.song_id)); break;
    case "add_text": items.push({ id: uid(), kind: "text", title: cmd.title, subtitle: "", slides: toSlides(cmd.text, false) }); break;
    case "add_presentation": items.push({ id: uid(), kind: "presentation", title: cmd.title, subtitle: `${cmd.slides.length} slides`, slides: cmd.slides }); break;
    case "add_bible": throw new Error("Bíblia não disponível no modo demonstração");
    case "refresh_song":
      for (const it of items.filter((i) => i.kind === "song" && i.source === String(cmd.song_id))) {
        const f = songItem(cmd.song_id);
        it.title = f.title; it.subtitle = f.subtitle;
        Object.assign(it, inKey(f, it.song?.play_key ?? ""));
      }
      break;
    case "set_song_key": {
      const it = get(cmd.item);
      const key = cmd.key.trim();
      if (key && keyRoot(key) === null) throw new Error(`tom “${key}” não existe (use C, D, F#, Bb, Em…)`);
      if (it.kind !== "song" || !it.source) throw new Error("só músicas mudam de tom");
      const f = songItem(Number(it.source));
      if (key && keyRoot(f.song!.key) === null) throw new Error("Informe o tom da música (Editar letra) para mudar de tom.");
      Object.assign(it, inKey(f, key));
      break;
    }
    case "remove_item": items.splice(items.indexOf(get(cmd.item)), 1); break;
    case "move_item": {
      const it = get(cmd.item);
      items.splice(items.indexOf(it), 1);
      items.splice(Math.min(cmd.to, items.length), 0, it);
      break;
    }
    case "clear_service": items.length = 0; break;
    case "set_service_name": state.service.name = cmd.name; break;
    case "preview": get(cmd.item); state.preview = { item: cmd.item, slide: cmd.slide }; break;
    case "go_live": goLive(get(cmd.item), cmd.slide); break;
    case "preview_to_live": if (state.preview) goLive(get(state.preview.item), state.preview.slide); break;
    case "next":
    case "prev": {
      const c = state.live;
      if (!c) { if (cmd.type === "next" && state.preview) goLive(get(state.preview.item), state.preview.slide); break; }
      const it = get(c.item);
      const n = cmd.type === "next" ? Math.min(c.slide + 1, it.slides.length - 1) : Math.max(c.slide - 1, 0);
      goLive(it, n);
      break;
    }
    case "set_mode": state.mode = cmd.mode; break;
    case "toggle_mode": state.mode = state.mode === cmd.mode ? "normal" : cmd.mode; break;
    case "set_media_layer": {
      const it = mediaItem(cmd.media_id);
      const m = it.media!;
      if (m.kind === "audio") {
        silenceVideo();
        state.live_audio = m; state.live_audio_item = null;
        state.audio_playback = { ...state.audio_playback, playing: true, position_ms: 0, at_ms: Date.now() };
      } else {
        state.live_media = m; state.live_media_item = null; state.live_camera = null;
        state.playback = { ...state.playback, playing: m.kind === "video", position_ms: 0, at_ms: Date.now(), muted: !cmd.sound };
        if (state.mode === "background") state.mode = "normal";
      }
      break;
    }
    case "clear_text": state.live = null; break;
    case "clear_media": state.live_media = null; state.live_media_item = null; state.live_camera = null; break;
    case "show_camera":
      if (!state.cameras.some((c) => c.id === cmd.id)) throw new Error("câmera não encontrada");
      dropServiceMedia(); state.live = null; state.live_camera = cmd.id;
      if (state.mode !== "black") state.mode = "normal";
      break;
    case "hide_camera": state.live_camera = null; break;
    case "stop_audio": state.live_audio = null; state.live_audio_item = null; break;
    case "set_wallpaper": state.wallpaper = cmd.wallpaper; localStorage.setItem("lumen-demo-wallpaper", JSON.stringify(cmd.wallpaper)); break;
    case "clear_live": state.live = null; state.live_media = null; state.live_media_item = null; state.live_camera = null; if (state.mode !== "black") state.mode = "normal"; break;
    case "set_transition": state.transition = cmd.transition; state.transition_ms = cmd.ms; break;
    case "show_alert":
      state.alert = cmd.text.trim() ? { text: cmd.text.trim() } : null;
      if (state.alert) state.stage.stats.alerts++;
      break;
    case "hide_alert": state.alert = null; break;
    case "add_media": items.push(mediaItem(cmd.media_id)); break;
    case "media_play": case "media_pause": case "media_seek": case "media_volume": case "media_mute": {
      const key = cmd.audio ? "audio_playback" : "playback";
      const p = { ...state[key] };
      const now = Date.now();
      if (cmd.type === "media_play" && !p.playing) { p.playing = true; p.at_ms = now; }
      if (cmd.type === "media_pause") { p.position_ms = p.playing ? p.position_ms + now - p.at_ms : p.position_ms; p.at_ms = now; p.playing = false; }
      if (cmd.type === "media_seek") { p.position_ms = cmd.ms; p.at_ms = now; }
      if (cmd.type === "media_volume") p.volume = Math.min(100, cmd.volume);
      if (cmd.type === "media_mute") p.muted = cmd.muted;
      state[key] = p;
      if (cmd.type === "media_play" || (cmd.type === "media_mute" && !cmd.muted && !cmd.audio)) pauseOther(!!cmd.audio);
      break;
    }
    case "stage_message": state.stage.message = cmd.text.trim() ? { text: cmd.text.trim(), at_ms: Date.now() } : null; break;
    case "clear_stage_message": state.stage.message = null; break;
    case "preach_start": {
      const t = state.stage.preach;
      if (!t.running) { t.running = true; t.at_ms = Date.now(); }
      state.stage.service_started_ms ??= Date.now();
      break;
    }
    case "preach_pause": { const t = state.stage.preach; t.elapsed_ms = timerElapsed(t); t.at_ms = Date.now(); t.running = false; break; }
    case "preach_reset": { const t = state.stage.preach; t.elapsed_ms = 0; t.at_ms = Date.now(); break; }
    case "set_preach_goal": state.stage.preach.goal_ms = Math.min(600, cmd.minutes) * 60000; break;
    case "reset_service_clock": {
      const goal = state.stage.preach.goal_ms;
      state.stage = { message: null, preach: { running: false, elapsed_ms: 0, at_ms: 0, goal_ms: goal }, service_started_ms: null,
        stats: { slides: 0, songs: 0, verses: 0, videos: 0, alerts: 0, worship_ms: 0, worship_since: null } };
      break;
    }
    case "approve_pending": case "reject_pending":
      state.pending = (state.pending ?? []).filter((p) => p.id !== cmd.id);
      break;
    case "set_item_loop": {
      const it = get(cmd.item);
      if (it.media) it.media.looped = cmd.looped;
      if (state.live_media_item === cmd.item && state.live_media) state.live_media = { ...state.live_media, looped: cmd.looped };
      if (state.live_audio_item === cmd.item && state.live_audio) state.live_audio = { ...state.live_audio, looped: cmd.looped };
      break;
    }
  }
}

const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

export const mock = {
  onState(cb: (s: LiveState) => void) {
    listeners.add(cb);
  },
  onPerf(cb: (p: PerfSettings) => void) {
    perfListeners.add(cb);
  },
  onGeneral(cb: (g: GeneralSettings) => void) {
    generalListeners.add(cb);
  },
  onMedia(cb: () => void) {
    mediaListeners.add(cb);
  },
  onOutputs(cb: (l: OutputConfig[]) => void) {
    outputListeners.add(cb);
  },
  onScreens(cb: () => void) {
    screenListeners.add(cb);
  },
  /** No navegador não há caminho de arquivo: a interface passa os File. */
  importFiles(files: File[], background: boolean) {
    const added: MediaItem[] = [];
    const skipped: [string, string][] = [];
    for (const f of files) {
      const kind: MediaKind | null = f.type.startsWith("video/") ? "video" : f.type.startsWith("image/") ? "image" : f.type.startsWith("audio/") ? "audio" : null;
      if (!kind) { skipped.push([f.name, "formato não suportado"]); continue; }
      const m: MediaItem = {
        id: Math.max(0, ...mediaLib.map((x) => x.id)) + 1, kind, name: f.name.replace(/\.[^.]+$/, ""),
        file: URL.createObjectURL(f), thumb: null, width: 0, height: 0, duration_ms: 0, size_bytes: f.size,
        background, looped: background && kind === "video",
      };
      mediaLib.unshift(m);
      added.push(m);
    }
    mediaChanged();
    return { added, skipped };
  },
  async invoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
    switch (cmd) {
      case "get_state": return structuredClone(state);
      case "apply": apply(args.cmd as Command); return null;
      case "search_songs": {
        const q = norm(String(args.query ?? "")).trim();
        return songs
          .filter((s) => !q || norm(`${s.title} ${s.artist} ${s.lyrics}`).includes(q))
          .map<SongSummary>(({ id, title, artist, key }) => ({ id, title, artist, key }));
      }
      case "get_song": {
        const s = songs.find((x) => x.id === args.id);
        if (!s) throw new Error("música não encontrada");
        return { ...s };
      }
      case "save_song": {
        const s = args.song as Song;
        if (!s.title.trim()) throw new Error("a música precisa de um título");
        if (s.id) {
          Object.assign(songs.find((x) => x.id === s.id)!, s);
          apply({ type: "refresh_song", song_id: s.id });
          return s.id;
        }
        const id = Math.max(0, ...songs.map((x) => x.id)) + 1;
        songs.push({ ...s, id });
        return id;
      }
      case "delete_song": songs.splice(songs.findIndex((x) => x.id === args.id), 1); return null;
      case "bible_versions": return [
        { abbrev: "BLIVRE", name: "Bíblia Livre", copyright: "Bíblia Livre (BLIVRE), © 2018 Diego Santos, Mario Sérgio e Marco Teles. Licença CC BY 4.0 Brasil.", builtin: true },
        { abbrev: "NBV", name: "Nova Bíblia Viva", copyright: "Biblica® Open Nova Bíblia Viva 2007, © 2007, 2010 Biblica, Inc. Licença CC BY-SA 4.0.", builtin: true },
        { abbrev: "BPM", name: "Bíblia Portuguesa Mundial", copyright: "Bíblia Portuguesa Mundial, domínio público.", builtin: true },
      ];
      case "bible_books": return [];
      case "media_folder": return "";
      case "media_extensions": return [["jpg", "jpeg", "png", "webp", "gif"], ["mp4", "webm"], ["mp3", "ogg", "wav", "m4a"]];
      case "list_media": {
        const f = args.filter as MediaFilter;
        const q = norm(String(args.query ?? ""));
        return mediaLib.filter((m) =>
          (f === "all" || (f === "images" && m.kind === "image") || (f === "videos" && m.kind === "video") || (f === "audios" && m.kind === "audio") || (f === "backgrounds" && m.background))
          && norm(m.name).includes(q)).map((m) => ({ ...m }));
      }
      case "import_media": throw new Error("No modo demonstração use o botão de importar (arquivos do navegador).");
      case "set_media_info": { Object.assign(mediaLib.find((m) => m.id === args.id)!, args.info); mediaChanged(); return null; }
      case "save_media_thumb": {
        const m = mediaLib.find((x) => x.id === args.id)!;
        m.thumb = URL.createObjectURL(new Blob([new Uint8Array(args.jpeg as number[])], { type: "image/jpeg" }));
        mediaChanged();
        return null;
      }
      case "rename_media": { mediaLib.find((m) => m.id === args.id)!.name = String(args.name); mediaChanged(); return null; }
      case "set_media_flags": {
        Object.assign(mediaLib.find((m) => m.id === args.id)!, { background: args.background, looped: args.looped });
        mediaChanged();
        return null;
      }
      case "delete_media": mediaLib.splice(mediaLib.findIndex((m) => m.id === args.id), 1); mediaChanged(); return null;
      case "monitors":
        return [
          { index: 0, name: "Monitor do operador", width: screen.width, height: screen.height, primary: true },
          { index: 1, name: "Projetor (demonstração)", width: 1920, height: 1080, primary: false },
        ];
      case "open_output": window.open(`${location.pathname}#/output`, "lumen-output", "width=960,height=540"); return false;
      case "close_output": return null;
      case "get_outputs": return loadOutputs();
      case "set_outputs": {
        const l = args.list as OutputConfig[];
        localStorage.setItem(OUTPUTS_KEY, JSON.stringify(l));
        for (const [id, w] of openWins) if (!l.some((o) => o.id === id)) { w.close(); openWins.delete(id); }
        const now = loadOutputs();
        outputListeners.forEach((f) => f(now));
        screensChanged();
        return now;
      }
      case "get_pairing": case "new_pin": case "set_pairing_required": case "remove_device": case "set_device_role": {
        const d = JSON.parse(localStorage.getItem("lumen-demo-pairing") ?? "null") ?? {
          pin: "4821", require: true,
          devices: [
            { token: "t1", name: "Celular do técnico", paired_ms: Date.now() - 86400000, last_ms: Date.now() - 60000 },
            { token: "t2", name: "Tablet do louvor", paired_ms: Date.now() - 86400000, last_ms: Date.now() - 300000, role: "musician" },
          ],
        };
        if (cmd === "set_device_role") {
          const dev = d.devices.find((x: { token: string }) => x.token === args?.token);
          if (dev) dev.role = args?.role ?? null;
        }
        if (cmd === "new_pin") d.pin = String(Math.floor(Math.random() * 10000)).padStart(4, "0");
        if (cmd === "set_pairing_required") d.require = args?.required;
        if (cmd === "remove_device") d.devices = d.devices.filter((x: { token: string }) => x.token !== args?.token);
        localStorage.setItem("lumen-demo-pairing", JSON.stringify(d));
        return d;
      }
      case "local_cameras":
        return [{ device: "test", name: "Imagem de teste", id: "pc-test", on: state.cameras.some((c) => c.id === "pc-test") }];
      case "set_local_camera": {
        state.cameras = state.cameras.filter((c) => c.id !== "pc-test");
        if (args?.on) state.cameras.push({ id: "pc-test", name: "Imagem de teste (computador)" });
        if (state.live_camera && !state.cameras.some((c) => c.id === state.live_camera)) state.live_camera = null;
        publish();
        return null;
      }
      case "android_app":
        // Demonstração: um QR de enfeite.
        return { version_name: "0.2.0", version_code: 1, size: 19_600_000, url: "http://192.168.0.10:7070/app",
          qr: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#fff"/><path d="M1 1h3v3H1zM6 1h3v3H6zM1 6h3v3H1zM6 6h1v1H6zM8 8h1v1H8z"/></svg>' };
      case "network_info": {
        // Demonstração: mostra como fica, sem servidor de verdade.
        const base = "http://192.168.0.10:7070";
        return { running: true, base_url: base, connected: {}, qr: {} };
      }
      case "open_screens": return [...openWins].filter(([, w]) => !w.closed).map(([id]) => id);
      case "open_screen": {
        const id = String(args.id);
        const route = id === "main" ? "#/output" : `#/output/${id}`;
        const w = window.open(`${location.pathname}${route}`, `lumen-${id}`, "width=960,height=540");
        if (w) openWins.set(id, w);
        screensChanged();
        return false;
      }
      case "close_screen": openWins.get(String(args.id))?.close(); openWins.delete(String(args.id)); screensChanged(); return null;
      case "identify_monitors": return null;
      case "system_stats": {
        const t = Date.now() / 4000;
        return { cpu: 12 + 6 * Math.sin(t), app_ram_mb: 310, ram_used_pct: 41, disk_free_gb: 182, disk_free_pct: 38, cpu_temp_c: 56 + 3 * Math.sin(t / 2) };
      }
      case "server_info": return { port: null, ip: null };
      case "get_general": {
        const saved = localStorage.getItem(GENERAL_KEY);
        return saved ? { ...defaultGeneral, ...JSON.parse(saved) } : { ...defaultGeneral };
      }
      case "set_general": {
        const general = args.settings as GeneralSettings;
        localStorage.setItem(GENERAL_KEY, JSON.stringify(general));
        generalListeners.forEach((l) => l(general));
        channel?.postMessage({ kind: "general", general });
        return null;
      }
      case "get_perf": {
        const saved = localStorage.getItem(PERF_KEY);
        return saved ? JSON.parse(saved) : null;
      }
      case "set_perf": {
        const perf = args.settings as PerfSettings;
        localStorage.setItem(PERF_KEY, JSON.stringify(perf));
        perfListeners.forEach((l) => l(perf));
        channel?.postMessage({ kind: "perf", perf });
        return null;
      }
      case "detect_hardware": {
        // O navegador só informa uma estimativa da memória (e às vezes nada).
        const nav = navigator as Navigator & { deviceMemory?: number };
        const webgl = String(args.webgl ?? "");
        await new Promise((r) => setTimeout(r, 600));
        return recommend({
          os: navigator.platform,
          cpu: "",
          threads: navigator.hardwareConcurrency || 2,
          ram_mb: (nav.deviceMemory ?? 0) * 1024,
          gpu: classifyGpu(webgl),
          gpu_name: webgl,
        });
      }
      case "network_interfaces": return [{ name: "wlan0", ip: "192.168.0.10" }];
      case "midi_devices": return [];
      case "backup_info": return { dir: null, default_dir: "(pasta do Lumen)/backups", last_ms: 0, files: [] };
      case "open_logs_folder": case "open_media_folder": case "save_text":
      case "backup_now": case "restore_backup":
        throw new Error("Disponível só no programa instalado.");
      default: throw new Error(`“${cmd}” não existe no modo demonstração`);
    }
  },
};
