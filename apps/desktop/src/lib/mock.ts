// Núcleo simulado para abrir a interface no navegador comum (npm run dev),
// sem o Tauri. Serve só para desenvolver e revisar telas: o comportamento
// de verdade está em crates/lumen-core (Rust).
import type { Command, Conversion, GeneralSettings, LiveState, MediaFilter, MediaItem, MediaKind, OutputConfig, Presentation, ServiceItem, Slide, Song, SongSummary } from "./api";
import { DEFAULT_STACK, raiseOf, restack, visualAir } from "./stack";
import { BUILTIN_BACKGROUNDS } from "./backgrounds";
import { DEFAULT_GENERAL, normalizeGeneral } from "./settings";
import { splitVerse, verseChars } from "./bible";
import { applySceneCommand, defaultSceneSet, firstInput, runAutos } from "./scenes";
import { applyInteractive, emptyInteractive, quizDue } from "./interactive";
import { timerElapsed } from "./api";
import { classifyGpu, recommend, type PerfSettings } from "./perf";
import { guessKey, keyRoot, semitones, songSlides, transposeRows, usesFlats } from "./chords";
import { DEMO_BIBLE_VERSION, DEMO_CHAPTERS } from "./demoBible";

/** QR de enfeite da demonstração. */
const DEMO_QR = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#fff"/><path d="M1 1h3v3H1zM6 1h3v3H6zM1 6h3v3H1zM6 6h1v1H6zM8 8h1v1H8z"/></svg>';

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
  live_audio: null, live_audio_item: null, phone_load: [],
  audio_playback: { playing: false, position_ms: 0, at_ms: 0, volume: 100, muted: false },
  // Na demonstração há um celular "conectado" (sem imagem de verdade).
  cameras: [{ id: "demo", name: "Celular (demonstração)" }],
  live_camera: null,
  scene_set: { ...defaultSceneSet(), ...(JSON.parse(localStorage.getItem("lumen-demo-scenes") ?? "null") ?? {}) },
  buses: [],
  interactive: emptyInteractive(),
  mode: "normal",
  wallpaper: JSON.parse(localStorage.getItem("lumen-demo-wallpaper") ?? "null") ?? { type: "gradient", from: "#141B3A", to: "#3B1F52" },
  transition: "fade", transition_ms: 300,
  stack: [...DEFAULT_STACK],
  stage: {
    message: null,
    preach: { running: false, elapsed_ms: 0, at_ms: 0, goal_ms: 40 * 60000 },
    service_started_ms: null,
    stats: { slides: 0, songs: 0, verses: 0, videos: 0, worship_ms: 0, worship_since: null },
  },
};

firstInput(state);

// ---------- Saídas (modo demonstração) ----------
const OUTPUTS_KEY = "lumen-demo-outputs";
const outputListeners = new Set<(l: OutputConfig[]) => void>();
const screenListeners = new Set<() => void>();
const openWins = new Map<string, Window>();
const defaultMain: OutputConfig = {
  id: "main", name: "Telão principal", role: "presentation", monitor: null, auto_open: true,
  layers: { media: true, text: true, clock: false }, safe_margin: 0, text_scale: 100, network: false, scenes: false, quality: "auto",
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
  firstInput(state);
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

// Conversão de vídeo de mentira: só o andamento.
let converting: Conversion[] = [];
const convListeners: ((l: Conversion[]) => void)[] = [];
const convChanged = () => convListeners.forEach((l) => l(converting.map((c) => ({ ...c }))));
function convertStep() {
  const c = converting[0];
  if (!c) return;
  c.step = "running";
  c.percent = Math.min(100, c.percent + 4);
  if (c.percent === 100) {
    const m = mediaLib.find((x) => x.id === c.id);
    if (m) Object.assign(m, { codec: "h264", heavy: false, original: m.file });
    converting = converting.slice(1);
    mediaChanged();
  }
  convChanged();
  if (converting.length) setTimeout(convertStep, 200);
}

// ----- Apresentações (demonstração: uma de exemplo, em texto; importar só no programa instalado) -----
const presentations: Presentation[] = [
  {
    id: 1, title: "Avisos da semana", size_bytes: 48_000, from_phone: false, added_at: Math.floor(Date.now() / 1000) - 86_400,
    slides: [
      { label: "Bem-vindos", text: "Bem-vindos!\nQue bom ter você aqui hoje" },
      { label: "Reunião de oração", text: "Reunião de oração\nQuarta-feira, 19h30" },
      { label: "Escola bíblica", text: "Escola bíblica\nDomingo, 9h" },
    ],
  },
];
const presListeners = new Set<() => void>();
const presChanged = () => presListeners.forEach((l) => l());
const fmt = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, "0")}`;

function mediaItem(id: number): ServiceItem {
  const m = mediaLib.find((x) => x.id === id);
  if (!m) throw new Error("mídia não encontrada");
  return {
    id: uid(), kind: m.kind, title: m.name,
    subtitle: m.kind === "video" ? `Vídeo · ${fmt(m.duration_ms)}` : m.kind === "audio" ? `Áudio · ${fmt(m.duration_ms)}` : m.width ? `Imagem · ${m.width}×${m.height}` : "Imagem",
    source: String(m.id),
    slides: [{ label: m.kind === "video" ? "Vídeo" : m.kind === "audio" ? "Música" : "Imagem", text: "" }],
    media: { id: m.id, kind: m.kind, file: m.file, thumb: m.thumb, looped: m.looped, duration_ms: m.duration_ms, volume: m.volume },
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

// ----- Bíblia (demonstração: só alguns capítulos da BPM; o núcleo faz o mesmo em engine.rs) -----
const DEMO_BOOKS = [
  { n: 19, name: "Salmos", chapters: 150, keys: ["sl", "sal", "salmo", "salmos"] },
  { n: 43, name: "João", chapters: 21, keys: ["jo", "joao", "joão"] },
];
type BibleRef = { book: number; name: string; chapter: number; start: number | null; end: number | null };
const DEMO_HINT = "No modo demonstração só há Salmos 23 e 24 e João 3 (BPM).";

function parseRef(input: string): BibleRef {
  const m = input.trim().toLowerCase().match(/^(\D+?)\s*(\d+)(?:[\s:.]+(\d+))?(?:\s*-\s*(\d+))?\s*$/);
  const b = m && DEMO_BOOKS.find((x) => x.keys.includes(m[1].replace(/[\s.]/g, "")));
  if (!m || !b) throw new Error(DEMO_HINT);
  const start = m[3] ? Number(m[3]) || null : null;
  return { book: b.n, name: b.name, chapter: Number(m[2]), start, end: start && m[4] ? Number(m[4]) : null };
}
const refDisplay = (r: BibleRef) =>
  `${r.name} ${r.chapter}` + (r.start ? `:${r.start}` + (r.end && r.end > r.start ? `-${r.end}` : "") : "");
const demoVerses = (r: BibleRef, version: string) =>
  version.toUpperCase() === DEMO_BIBLE_VERSION ? (DEMO_CHAPTERS[`${r.book}:${r.chapter}`] ?? []) : [];

/** Item da Bíblia: os versículos pedidos, ou o capítulo inteiro (`whole`). */
function bibleItem(r: BibleRef, version: string, whole: boolean): ServiceItem | null {
  const all = demoVerses(r, version);
  const a = whole ? 1 : (r.start ?? 1);
  const b = whole || r.start === null ? all.length : (r.end ?? r.start);
  const verses = all.map((text, i) => ({ verse: i + 1, text })).filter((v) => v.verse >= a && v.verse <= b);
  if (!verses.length) return null;
  const V = version.toUpperCase();
  const shown = whole ? refDisplay({ ...r, start: null }) : refDisplay({ ...r, start: verses[0].verse, end: verses[verses.length - 1].verse });
  return {
    id: uid(), kind: "bible", title: shown, subtitle: `${V} · ${verses.length} versículos`, source: `${shown}|${V}`,
    slides: verses.flatMap((v) => splitVerse(v.text, verseChars(demoGeneral().text)).map((text, i, all) => ({
      label: `${r.chapter}:${v.verse}`, text, footer_kind: "reference" as const,
      footer: `${r.name.toUpperCase()} ${r.chapter}:${v.verse}${all.length > 1 ? ` (${i + 1}/${all.length})` : ""} · ${V}`,
    }))),
  };
}

/** Onde a leitura continua depois (ou antes) de um item da Bíblia. */
function bibleContinue(it: ServiceItem, forward: boolean): { item: ServiceItem; at: number } | null {
  const cut = it.source?.lastIndexOf("|") ?? -1;
  if (cut < 0) return null;
  const r = parseRef(it.source!.slice(0, cut));
  const version = it.source!.slice(cut + 1);
  const edge = forward ? it.slides[it.slides.length - 1] : it.slides[0];
  const [chapter, verse] = (edge?.label ?? "").split(":").map(Number);
  const chap = bibleItem({ ...r, chapter }, version, true);
  const at = chap ? chap.slides.map((s) => s.label) : [];
  const p = forward ? at.lastIndexOf(`${chapter}:${verse}`) : at.indexOf(`${chapter}:${verse}`);
  if (chap && p >= 0 && (forward ? p + 1 < chap.slides.length : p > 0)) return { item: chap, at: forward ? p + 1 : p - 1 };
  // Capítulo vizinho (a demonstração não passa de livro).
  const book = DEMO_BOOKS.find((b) => b.n === r.book)!;
  const next = forward ? chapter + 1 : chapter - 1;
  if (next < 1 || next > book.chapters) return null;
  const other = bibleItem({ ...r, chapter: next }, version, true);
  return other && { item: other, at: forward ? 0 : other.slides.length - 1 };
}

/** Projeta na hora (Bíblia, apresentação), reaproveitando o mesmo conteúdo já no culto. */
// Igual ao AddSong/AddMedia do núcleo: na hora reaproveita o que já está no culto; "Adicionar ao
// culto" de um que entrou na hora faz ele ficar.
function addOnce(fresh: ServiceItem, adhoc: boolean) {
  const it = state.service.items.find((i) => i.kind === fresh.kind && i.source === fresh.source && (adhoc || i.adhoc));
  if (it) it.adhoc = !!it.adhoc && adhoc;
  else state.service.items.push(adhoc ? { ...fresh, adhoc } : fresh);
}

function showNow(fresh: ServiceItem, at: number, preview: boolean) {
  const items = state.service.items;
  let it = items.find((i) => i.kind === fresh.kind && i.source === fresh.source);
  if (it) Object.assign(it, { ...fresh, id: it.id, adhoc: it.adhoc });
  else items.push((it = { ...fresh, adhoc: true }));
  if (preview) state.preview = { item: it.id, slide: at };
  else goLive(it, at);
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
    state.playback = { ...state.playback, playing: item.kind === "video", position_ms: 0, at_ms: Date.now(), muted: false, volume: item.media.volume ?? state.playback.volume };
    // O texto que estava no ar fica embaixo, esperando (volta quando o vídeo acaba ou a foto sai).
    if (!state.live) state.preview = nextCursor;
  } else if (item.media && item.kind === "audio") {
    silenceVideo();
    state.live_audio = item.media;
    state.live_audio_item = item.id;
    state.audio_playback = { ...state.audio_playback, playing: true, position_ms: 0, at_ms: Date.now(), volume: item.media.volume ?? state.audio_playback.volume };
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

// A contagem que zerou sai do telão sozinha 10 s depois (Engine::tick no Rust). Só na janela do operador.
if (!isOutputWindow) {
  setInterval(() => {
    const c = state.interactive.countdown;
    const expired = state.interactive.showing === "countdown" && !!c && c.paused_left_ms == null && Date.now() >= c.ends_ms + 10_000;
    if (expired && demoGeneral().countdown_auto_off) apply({ type: "interactive_show", what: null });
    // Automático do quiz: mostra a resposta e passa para a próxima.
    if (quizDue(state.interactive, Date.now())) apply({ type: "quiz_tick" });
    // O vídeo e a música que acabaram saem do ar.
    const [video, audio] = endedMedia();
    const hold = video && demoGeneral().video_end_hold;
    if ((video && !hold) || audio) apply({ type: "media_ended", hold });
  }, 250);
}

/** O vídeo e a música no ar que já tocaram até o fim (`ended` em engine.rs). */
function endedMedia(): [boolean, boolean] {
  const over = (m: typeof state.live_media, kind: string, p: typeof state.playback) =>
    !!m && m.kind === kind && !m.looped && m.duration_ms > 0 && p.playing && p.position_ms + Date.now() - p.at_ms >= m.duration_ms;
  return [over(state.live_media, "video", state.playback), over(state.live_audio, "audio", state.audio_playback)];
}

function apply(cmd: Command) {
  const before = structuredClone(state);
  // Pilha dinâmica: o que entrou agora fica por cima (stack.ts).
  const raise = visualAir(state, cmd, raiseOf(cmd));
  if (applyInteractive(state.interactive, cmd)) {
    if (raise) restack(before, state, raise);
    runAutos(before, state);
    publish();
    return;
  }
  if (applySceneCommand(state, cmd)) {
    localStorage.setItem("lumen-demo-scenes", JSON.stringify(state.scene_set));
    publish();
    return;
  }
  applyOther(cmd);
  if (raise) restack(before, state, raise);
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
    case "add_song": addOnce(songItem(cmd.song_id), !!cmd.adhoc); break;
    case "add_text": items.push({ id: uid(), kind: "text", title: cmd.title, subtitle: "", slides: toSlides(cmd.text, false) }); break;
    case "add_presentation": items.push({ id: uid(), kind: "presentation", title: cmd.title, subtitle: `${cmd.slides.length} slides`, slides: cmd.slides }); break;
    case "refresh_bible":
      for (const it of items.filter((i) => i.kind === "bible" && i.source)) {
        const cut = it.source!.lastIndexOf("|");
        const fresh = bibleItem(parseRef(it.source!.slice(0, cut)), it.source!.slice(cut + 1), false);
        if (!fresh) continue;
        for (const c of [state.live, state.preview]) {
          if (c?.item === it.id) c.slide = Math.max(0, fresh.slides.findIndex((s) => s.label === it.slides[c.slide]?.label));
        }
        it.slides = fresh.slides;
      }
      break;
    case "set_bible_version": state.bible_version = cmd.version.trim().toUpperCase(); break;
    case "add_bible": {
      const r = parseRef(cmd.reference);
      const it = bibleItem(r, cmd.version, false);
      if (!it) throw new Error(`${refDisplay(r)} (${cmd.version.toUpperCase()}) não encontrado. ${DEMO_HINT}`);
      items.push(it);
      break;
    }
    case "show_bible": {
      const r = parseRef(cmd.reference);
      const fresh = bibleItem(r, cmd.version, true);
      const at = fresh ? fresh.slides.findIndex((s) => s.label === `${r.chapter}:${r.start ?? 1}`) : -1;
      if (!fresh || at < 0) throw new Error(`${refDisplay(r)} (${cmd.version.toUpperCase()}) não encontrado. ${DEMO_HINT}`);
      showNow(fresh, at, !!cmd.preview);
      state.bible_version = cmd.version.trim().toUpperCase();
      break;
    }
    case "show_presentation": {
      const p = presentations.find((x) => x.id === cmd.id);
      if (!p || !p.slides.length) throw new Error(`apresentação ${cmd.id} não encontrada`);
      const fresh: ServiceItem = {
        id: uid(), kind: "presentation", title: p.title, subtitle: `${p.slides.length} slides`,
        source: `presentation:${p.id}`, slides: p.slides.map((x) => ({ ...x })),
      };
      showNow(fresh, Math.min(cmd.slide ?? 0, p.slides.length - 1), !!cmd.preview);
      break;
    }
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
      const fwd = cmd.type === "next";
      // Bíblia na ponta do item: continua no versículo vizinho (mesmo item).
      if (it.kind === "bible" && (fwd ? c.slide + 1 >= it.slides.length : c.slide === 0)) {
        const more = bibleContinue(it, fwd);
        if (more) { Object.assign(it, { ...more.item, id: it.id }); goLive(it, more.at); break; }
      }
      const n = fwd ? Math.min(c.slide + 1, it.slides.length - 1) : Math.max(c.slide - 1, 0);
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
        state.audio_playback = { ...state.audio_playback, playing: true, position_ms: 0, at_ms: Date.now(), volume: m.volume ?? state.audio_playback.volume };
      } else {
        state.live_media = m; state.live_media_item = null; state.live_camera = null;
        state.playback = { ...state.playback, playing: m.kind === "video", position_ms: 0, at_ms: Date.now(), muted: !cmd.sound, volume: m.volume ?? state.playback.volume };
        if (state.mode === "background") state.mode = "normal";
      }
      break;
    }
    case "show_remote":
    {
      const m = { id: 0, kind: cmd.kind ?? "video", file: `celular:${cmd.name}`, thumb: null, looped: false, duration_ms: cmd.duration_ms ?? 0, name: cmd.name };
      const pb = { playing: m.kind !== "image", position_ms: 0, at_ms: Date.now(), muted: false };
      if (m.kind === "audio") {
        state.live_audio = m; state.live_audio_item = null;
        state.audio_playback = { ...state.audio_playback, ...pb };
      } else {
        state.live_media = m; state.live_media_item = null; state.live_camera = null;
        state.playback = { ...state.playback, ...pb };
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
    case "media_ended": {
      const [video, audio] = endedMedia();
      if (video && !cmd.hold) { state.live_media = null; state.live_media_item = null; }
      if (audio) { state.live_audio = null; state.live_audio_item = null; }
      break;
    }
    case "set_wallpaper": state.wallpaper = cmd.wallpaper; localStorage.setItem("lumen-demo-wallpaper", JSON.stringify(cmd.wallpaper)); break;
    case "clear_live":
      state.live = null; state.live_media = null; state.live_media_item = null; state.live_camera = null;
      // "Tirar tudo" é tudo: interativo e aviso também saem.
      state.interactive = { ...state.interactive, showing: null };
      if (state.mode !== "black") state.mode = "normal";
      break;
    case "set_transition": state.transition = cmd.transition; state.transition_ms = cmd.ms; break;
    case "add_media": addOnce(mediaItem(cmd.media_id), !!cmd.adhoc); break;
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
        stats: { slides: 0, songs: 0, verses: 0, videos: 0, worship_ms: 0, worship_since: null } };
      break;
    }
    case "approve_pending": case "reject_pending":
      state.pending = (state.pending ?? []).filter((p) => p.id !== cmd.id);
      break;
    case "set_item_volume": {
      const it = state.service.items.find((i) => i.id === cmd.item);
      if (it?.media) it.media = { ...it.media, volume: cmd.volume };
      break;
    }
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
  onConversions(cb: (l: Conversion[]) => void) { convListeners.push(cb); },
  onMedia(cb: () => void) {
    mediaListeners.add(cb);
  },
  onPresentations(cb: () => void) {
    presListeners.add(cb);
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
      // A demonstração só traz trechos da BPM (o programa instalado traz as três versões inteiras).
      case "autostart_enabled": return false;
      case "tray_visible": return false;
      case "ui_log": return null;
      case "sound_info": return { available: false, devices: [] };
      case "sound_levels": {
        // Demonstração: um som de mentira enquanto algo toca.
        const on = (p: { playing: boolean; muted: boolean; volume: number }, x: unknown) =>
          x && p.playing && !p.muted ? Math.max(0, 0.7 + Math.random() * 0.25 + Math.log10(Math.max(1, p.volume) / 100)) : 0;
        return [on(state.playback, state.live_media?.kind === "video"), on(state.audio_playback, state.live_audio), 0, 0, 0];
      }
      case "sound_programs": {
        const on = (JSON.parse(localStorage.getItem(GENERAL_KEY) ?? "{}") as Partial<GeneralSettings>).sound?.computer ?? false;
        return { supported: true, on, programs: on ? [{ name: "Google Chrome", level: 0.5 + Math.random() * 0.3 }, { name: "VLC media player", level: 0 }] : [],
          follows: on ? state.cameras.filter((c) => c.id === "pc-janela-1").map((c) => ({ program: "Google Chrome", id: c.id, when: "on_air", on: false })) : [] };
      }
      case "sound_test": throw new Error("O teste de som só existe no programa instalado.");
      case "bug_report":
      case "open_reports_folder":
        throw new Error("O relatório de erro só existe no programa instalado.");
      case "set_autostart": throw new Error("Só no programa instalado (Linux ou Windows).");
      case "bible_versions": return [
        { abbrev: "BPM", name: "Bíblia Portuguesa Mundial", copyright: "Bíblia Portuguesa Mundial, domínio público.", builtin: true },
      ];
      case "bible_lookup": {
        const r = parseRef(String(args.reference));
        const book = DEMO_BOOKS.find((b) => b.n === r.book)!;
        return {
          display: refDisplay(r), book: r.book, book_name: r.name, chapter: r.chapter, chapters: book.chapters,
          verse_start: r.start, verse_end: r.end,
          verses: demoVerses(r, String(args.version)).map((text, i) => ({ book: r.book, chapter: r.chapter, verse: i + 1, text })),
        };
      }
      case "bible_books": return [];
      case "media_folder": return "";
      case "media_extensions": return [["jpg", "jpeg", "png", "webp", "gif"], ["mp4", "webm"], ["mp3", "ogg", "wav", "m4a"]];
      case "list_presentations": {
        const q = norm(String(args.query ?? ""));
        return presentations.filter((p) => norm(p.title).includes(q)).map((p) => structuredClone(p));
      }
      case "rename_presentation": {
        const p = presentations.find((x) => x.id === args.id);
        if (p) p.title = String(args.title).trim() || p.title;
        presChanged();
        return null;
      }
      case "delete_presentation": presentations.splice(presentations.findIndex((x) => x.id === args.id), 1); presChanged(); return null;
      case "import_presentation": throw new Error("Importar PowerPoint e PDF funciona no programa instalado (não na demonstração).");
      case "discard_presentation": return null;
      case "list_media": {
        const f = args.filter as MediaFilter;
        const q = norm(String(args.query ?? ""));
        return mediaLib.filter((m) =>
          (f === "all" || (f === "images" && m.kind === "image") || (f === "videos" && m.kind === "video") || (f === "audios" && m.kind === "audio") || (f === "backgrounds" && m.background))
          && norm(m.name).includes(q)).map((m) => ({ ...m }));
      }
      case "builtin_background": {
        // Na demonstração só existe a miniatura: serve como imagem.
        const b = BUILTIN_BACKGROUNDS.find((x) => x.id === args.id);
        if (!b) throw new Error("fundo pronto não existe");
        let m = mediaLib.find((x) => x.file === b.thumb);
        if (!m) {
          m = { id: Math.max(0, ...mediaLib.map((x) => x.id)) + 1, kind: "image", name: b.name, file: b.thumb, thumb: b.thumb,
            width: 1920, height: 1080, duration_ms: 0, size_bytes: 0, background: false, looped: false };
          mediaLib.unshift(m);
          mediaChanged();
        }
        return { ...m };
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
        // Quem já está no culto ou no ar acompanha.
        for (const it of [...state.service.items])
          if (it.media && it.media.id === args.id && it.media.looped !== args.looped) apply({ type: "set_item_loop", item: it.id, looped: !!args.looped });
        mediaChanged();
        return null;
      }
      case "set_media_volume": {
        mediaLib.find((m) => m.id === args.id)!.volume = args.volume as number | null;
        for (const it of [...state.service.items])
          if (it.media && it.media.id === args.id) apply({ type: "set_item_volume", item: it.id, volume: args.volume as number | null });
        mediaChanged();
        return null;
      }
      case "conversions": return converting.map((c) => ({ ...c }));
      case "convert_media": {
        if (converting.some((c) => c.id === args.id)) return null;
        converting = [...converting, { id: Number(args.id), percent: 0, step: "waiting" }];
        convChanged();
        if (converting.length === 1) setTimeout(convertStep, 200);
        return null;
      }
      case "cancel_conversion": converting = converting.filter((c) => c.id !== args.id); convChanged(); return null;
      case "restore_original": case "delete_original": {
        const m = mediaLib.find((x) => x.id === args.id)!;
        if (cmd === "restore_original") Object.assign(m, { codec: "av1", heavy: true });
        m.original = null;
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
        return [{ device: "test", path: "test", name: "Imagem de teste", id: "pc-test", on: state.cameras.some((c) => c.id === "pc-test") }];
      case "set_local_camera": {
        state.cameras = state.cameras.filter((c) => c.id !== "pc-test");
        if (args?.on) state.cameras.push({ id: "pc-test", name: "Imagem de teste (computador)" });
        if (state.live_camera && !state.cameras.some((c) => c.id === state.live_camera)) state.live_camera = null;
        publish();
        return null;
      }
      case "screen_sources": {
        // Demonstração: uma tela e duas janelas de mentira.
        const on = (id: string) => state.cameras.some((c) => c.id === id);
        return {
          note: null,
          list: [
            { key: "tela:0", kind: "screen", name: "Tela 1", detail: "1920×1080 · principal", id: "pc-tela-0", on: on("pc-tela-0") },
            { key: "janela:1", kind: "window", name: "Live da sede - YouTube - Google Chrome", detail: "Google-chrome", id: "pc-janela-1", on: on("pc-janela-1") },
            { key: "janela:2", kind: "window", name: "Avisos.pdf", detail: "Visualizador de documentos", id: "pc-janela-2", on: on("pc-janela-2") },
          ],
        };
      }
      case "set_screen_source": {
        const id = `pc-${String(args?.key).replace(":", "-")}`;
        state.cameras = state.cameras.filter((c) => c.id !== id);
        if (args?.on) state.cameras.push({ id, name: String(args?.name) });
        if (state.live_camera && !state.cameras.some((c) => c.id === state.live_camera)) state.live_camera = null;
        firstInput(state);
        publish();
        return null;
      }
      case "black_video_thumbs":
        return [];
      case "waiting_sources":
        return [];
      case "forget_source":
        return null;
      case "browser_list":
        return { available: false, note: "Na demonstração o navegador embutido não funciona (ele vem com o programa instalado).", sources: [] };
      case "android_app":
        // Demonstração: um QR de enfeite.
        return { version_name: "0.2.0", version_code: 1, size: 19_600_000, url: "http://192.168.0.10:7070/app",
          qr: DEMO_QR };
      case "network_info": {
        // Demonstração: mostra como fica, sem servidor de verdade.
        const base = "http://192.168.0.10:7070";
        return { running: true, base_url: base, connected: {}, links: {}, qr: {} };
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
        return { cpu: 12 + 6 * Math.sin(t), app_ram_mb: 310, ram_used_pct: 41, disk_free_gb: 182, disk_free_pct: 38, cpu_temp_c: 56 + 3 * Math.sin(t / 2), battery: { pct: 84, plugged: true } };
      }
      case "status_info": {
        const t = Date.now() / 4000;
        const open = [...openWins].filter(([, w]) => !w.closed).map(([id]) => id);
        return {
          system: { cpu: 12 + 6 * Math.sin(t), app_ram_mb: 310, ram_used_pct: 41, disk_free_gb: 182, disk_free_pct: 38, cpu_temp_c: 56, battery: { pct: 84, plugged: true } },
          screens: loadOutputs().map((o) => ({ id: o.id, name: o.name, network: o.network, open: open.includes(o.id), waiting: false, connected: 0 })),
          phones: [{ name: "Galaxy do Pedro", role: "Operador" }],
          base_url: null,
        };
      }
      case "server_info": return { port: null, ip: null, remote: "http://192.168.0.10:7070/controle", remote_qr: DEMO_QR };
      case "get_general": {
        const saved = localStorage.getItem(GENERAL_KEY);
        return saved ? { ...defaultGeneral, ...JSON.parse(saved) } : { ...defaultGeneral };
      }
      case "set_general": {
        // Cópia em JSON: o que vem da tela pode ter proxies do $state, que o BroadcastChannel não copia.
        const general = JSON.parse(JSON.stringify(args.settings)) as GeneralSettings;
        localStorage.setItem(GENERAL_KEY, JSON.stringify(general));
        channel?.postMessage({ kind: "general", general });
        generalListeners.forEach((l) => l(general));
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
      case "backup_now": case "restore_backup": case "quiz_tunnel":
        throw new Error("Disponível só no programa instalado.");
      case "quiz_tunnel_status": return { state: "off", url: null, error: null };
      default: throw new Error(`“${cmd}” não existe no modo demonstração`);
    }
  },
};
