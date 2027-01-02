// lumen.toml: as configurações em texto (Desempenho e rede › Arquivo).
// Só o básico do TOML que o arquivo usa: [seções], chave = "texto" | número | true/false.
import type { GeneralSettings, LogLevel, Role, TextStyle } from "./api";
import type { PerfSettings } from "./perf";

type Value = string | number | boolean;
type Doc = Record<string, Record<string, Value>>;

const COMMENTS: Record<string, string> = {
  "render.backend": "auto | vulkan | gl | dx12",
  "render.fps": '30 | 60 | "monitor"',
  "render.resolution": "p720 | p1080 | native",
  "render.profile": "light | balanced | full | custom",
  "network.interface": '"auto" ou o IP da placa',
  "general.theme": "dark | light | system",
  "general.log_level": "errors | normal | verbose",
  "general.audio_device": '"" (padrão do sistema) ou o nome do aparelho',
  "text.size": "auto | small | medium | large",
  "text.weight": "normal | semibold | bold",
  "text.align": "left | center | right",
  "text.position": "top | middle | bottom",
  "text.max_lines": "0 = livre",
  "text.bible_background": "imagem da mídia atrás dos versículos; vazio = sem fundo",
  "text.text_background_on": "fundo próprio atrás das músicas e textos (false = papel de parede)",
  "text.text_background": "imagem da mídia atrás das músicas e textos; vazio = preto liso",
  "remote.keep_days": "0 = sempre",
  "remote.default_role": "admin | operator | musician | preacher | display | camera",
  "remote.camera_link": "srt | webrtc (a câmera do celular pelo Wi-Fi)",
  "remote.screen_off": "dim | lock (apagar a tela do celular que filma)",
};

/** As configurações como seções do arquivo. */
export function toDoc(g: GeneralSettings, p: PerfSettings, requirePin: boolean): Doc {
  return {
    render: {
      profile: p.profile,
      backend: p.render_backend,
      fps: p.output_fps || "monitor",
      hw_decode: p.hw_decode,
      resolution: p.output_resolution,
      transitions: p.transitions,
      text_effects: p.text_effects,
      video_backgrounds: p.video_backgrounds,
      live_thumbnails: p.live_thumbnails,
      ui_animations: p.ui_animations,
      max_outputs: p.max_outputs,
      camera_preview_fps: p.camera_preview_fps,
    },
    network: {
      port: g.network.port,
      mdns: g.network.mdns,
      require_pin: requirePin,
      remote_enabled: g.remote_enabled,
      interface: g.network.interface ?? "auto",
    },
    general: {
      church_name: g.church_name,
      computer_name: g.computer_name,
      theme: g.theme,
      show_service: g.show_service,
      auto_open_output: g.auto_open_output,
      song_blank_end: g.song_blank_end,
      video_end_hold: g.video_end_hold,
      auto_convert: g.auto_convert,
      keep_phone_media: g.keep_phone_media,
      close_to_tray: g.close_to_tray,
      debug_mode: g.debug_mode,
      audio_device: g.audio_device ?? "",
      log_level: g.log_level,
    },
    // Fundo dos versículos e das letras: "" = preto liso.
    text: { ...g.text, bible_background: g.text.bible_background ?? "", text_background: g.text.text_background ?? "" },
    remote: { ...g.remote },
    backup: { auto: g.backup.auto, dir: g.backup.dir ?? "padrão", keep: g.backup.keep, include_media: g.backup.include_media },
  };
}

export function stringify(doc: Doc, only?: Record<string, string[]>): string {
  const out: string[] = [];
  for (const [sec, vals] of Object.entries(doc)) {
    if (only && !only[sec]) continue;
    if (out.length) out.push("");
    out.push(`[${sec}]`);
    const keys = Object.keys(vals).filter((k) => !only || only[sec].includes(k));
    const width = Math.max(...keys.map((k) => k.length));
    for (const k of keys) {
      const v = vals[k];
      const val = typeof v === "string" ? JSON.stringify(v) : String(v);
      const c = COMMENTS[`${sec}.${k}`];
      const line = `${k.padEnd(width)} = ${val}`;
      out.push(c ? `${line.padEnd(30)} # ${c}` : line);
    }
  }
  return out.join("\n") + "\n";
}

export function parse(text: string): Doc {
  const doc: Doc = {};
  let sec = "";
  text.split("\n").forEach((raw, i) => {
    const line = raw.trim();
    if (!line || line.startsWith("#")) return;
    const head = line.match(/^\[([a-z_.]+)\]\s*(#.*)?$/);
    if (head) {
      sec = head[1];
      doc[sec] ??= {};
      return;
    }
    const m = line.match(/^([A-Za-z0-9_]+)\s*=\s*(.+)$/);
    if (!m || !sec) throw new Error(`linha ${i + 1}: não entendi “${line}”`);
    const rest = m[2].trim();
    let v: Value;
    const str = rest.match(/^"((?:[^"\\]|\\.)*)"\s*(#.*)?$/);
    if (str) v = JSON.parse(`"${str[1]}"`);
    else {
      const bare = rest.replace(/\s+#.*$/, "").trim();
      if (bare === "true" || bare === "false") v = bare === "true";
      else if (/^-?\d+(\.\d+)?$/.test(bare)) v = Number(bare);
      else throw new Error(`linha ${i + 1}: valor inválido “${bare}” (texto vai entre aspas)`);
    }
    doc[sec][m[1]] = v;
  });
  return doc;
}

/**
 * Aplica o arquivo sobre as configurações atuais. Só valem chaves conhecidas
 * com o tipo certo; o resto é avisado.
 */
export function apply(doc: Doc, g: GeneralSettings, p: PerfSettings, requirePin: boolean) {
  const cur = toDoc(g, p, requirePin);
  const warnings: string[] = [];
  const val = (sec: string, key: string): Value | undefined => {
    const v = doc[sec]?.[key];
    if (v === undefined) return undefined;
    const want = cur[sec][key];
    const ok = typeof v === typeof want || (sec === "render" && key === "fps") || (sec === "network" && key === "interface") || (sec === "backup" && key === "dir");
    if (!ok) {
      warnings.push(`${sec}.${key}: tipo errado`);
      return undefined;
    }
    return v;
  };
  for (const [sec, vals] of Object.entries(doc)) {
    for (const k of Object.keys(vals)) if (!(sec in cur) || !(k in cur[sec])) warnings.push(`${sec}.${k}: não existe`);
  }
  const r = (k: string) => val("render", k);
  const fps = r("fps");
  const perf: PerfSettings = {
    ...p,
    profile: (r("profile") as PerfSettings["profile"]) ?? p.profile,
    render_backend: (r("backend") as PerfSettings["render_backend"]) ?? p.render_backend,
    output_fps: fps === undefined ? p.output_fps : typeof fps === "number" ? fps : 0,
    hw_decode: (r("hw_decode") as boolean) ?? p.hw_decode,
    output_resolution: (r("resolution") as PerfSettings["output_resolution"]) ?? p.output_resolution,
    transitions: (r("transitions") as boolean) ?? p.transitions,
    text_effects: (r("text_effects") as boolean) ?? p.text_effects,
    video_backgrounds: (r("video_backgrounds") as boolean) ?? p.video_backgrounds,
    live_thumbnails: (r("live_thumbnails") as boolean) ?? p.live_thumbnails,
    ui_animations: (r("ui_animations") as boolean) ?? p.ui_animations,
    max_outputs: (r("max_outputs") as number) ?? p.max_outputs,
    camera_preview_fps: (r("camera_preview_fps") as number) ?? p.camera_preview_fps,
  };
  const n = (k: string) => val("network", k);
  const iface = n("interface");
  const gen = (k: keyof GeneralSettings) => val("general", k);
  const text = { ...g.text };
  for (const k of Object.keys(text) as (keyof TextStyle)[]) {
    const v = val("text", k);
    if (v !== undefined) (text as Record<string, Value | null>)[k] = v;
  }
  if (!text.bible_background) text.bible_background = null;
  if (!text.text_background) text.text_background = null;
  const remote = { ...g.remote };
  for (const k of Object.keys(remote) as (keyof typeof remote)[]) {
    const v = val("remote", k);
    if (v !== undefined) (remote as Record<string, Value>)[k] = v;
  }
  const dir = val("backup", "dir");
  const general: GeneralSettings = {
    ...g,
    church_name: (gen("church_name") as string) ?? g.church_name,
    computer_name: (gen("computer_name") as string) ?? g.computer_name,
    theme: (gen("theme") as GeneralSettings["theme"]) ?? g.theme,
    show_service: (gen("show_service") as boolean) ?? g.show_service,
    auto_open_output: (gen("auto_open_output") as boolean) ?? g.auto_open_output,
    song_blank_end: (gen("song_blank_end") as boolean) ?? g.song_blank_end,
    video_end_hold: (gen("video_end_hold") as boolean) ?? g.video_end_hold,
    auto_convert: (gen("auto_convert") as boolean) ?? g.auto_convert,
    keep_phone_media: (gen("keep_phone_media") as boolean) ?? g.keep_phone_media,
    close_to_tray: (gen("close_to_tray") as boolean) ?? g.close_to_tray,
    debug_mode: (gen("debug_mode") as boolean) ?? g.debug_mode,
    audio_device: gen("audio_device") === undefined ? g.audio_device : String(gen("audio_device")) || null,
    log_level: (gen("log_level") as LogLevel) ?? g.log_level,
    remote_enabled: (n("remote_enabled") as boolean) ?? g.remote_enabled,
    network: {
      port: (n("port") as number) ?? g.network.port,
      mdns: (n("mdns") as boolean) ?? g.network.mdns,
      interface: iface === undefined ? g.network.interface : iface === "auto" || iface === "" ? null : String(iface),
    },
    text: { ...text, preset: text.preset },
    remote: { ...remote, default_role: remote.default_role as Role, camera_link: remote.camera_link as "srt" | "webrtc", screen_off: remote.screen_off as "dim" | "lock" },
    backup: {
      auto: (val("backup", "auto") as boolean) ?? g.backup.auto,
      dir: dir === undefined ? g.backup.dir : dir === "padrão" || dir === "" ? null : String(dir),
      keep: (val("backup", "keep") as number) ?? g.backup.keep,
      include_media: (val("backup", "include_media") as boolean) ?? g.backup.include_media,
    },
  };
  const pin = n("require_pin");
  return { general, perf, requirePin: typeof pin === "boolean" ? pin : requirePin, warnings };
}
