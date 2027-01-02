// Os sons da tela Cenas: um canal por som em uso e o estado de cada um ("Pronto", "Fora do ar",
// "Sem saída"…), para saber só de olhar que o som está funcionando, mesmo em silêncio.
import { api, type BrowserInfo } from "./api";
import { browsers } from "./browsers.svelte";
import { levels } from "./levels.svelte";
import { live } from "./live.svelte";
import { CHURCH, outProblem, programOf, sceneMusic, soundOuts, sourceOf, TECH, withProgram } from "./mixer";
import { browserIdOf, sourceKind } from "./sources";
import { sound } from "./sound.svelte";

export type Tone = "ok" | "wait" | "bad" | "off";
/** `dim`: o som não está saindo para o público; a barra fica cinza. */
export type Status = { tone: Tone; text: string; dim: boolean };
export type Channel = {
  id: string; icon: string; name: string; volume: number; muted: boolean; level: number; status: Status;
  set: (v: number) => void; mute: () => void;
};

const no = (tone: Tone, text: string): Status => ({ tone, text, dim: true });

function status(o: { routes: string[]; level: number; muted?: boolean; held?: boolean }): Status {
  const g = live.general;
  if (!g) return no("off", "—");
  if (o.muted) return no("off", "Mudo");
  if (o.held) return no("wait", "Fora do ar");
  const outs = soundOuts(g);
  const work = outs.filter((x) => o.routes.includes(x.id) && !outProblem(x, outs, sound.devices));
  if (!work.length) return no("bad", "Sem saída");
  if (work.every((x) => x.id === TECH)) return no("wait", "Só o técnico");
  const playing = o.level > 0.02;
  return { tone: "ok", text: !playing ? "Pronto" : work.some((x) => x.id === CHURCH) ? "Na igreja" : "Tocando", dim: false };
}

const fail = (e: unknown) => live.showError(String(e));

/** Vídeo ou música do Lumen. */
export function mediaChannel(audio: boolean): Channel | null {
  const g = live.general;
  const s = live.state;
  if (!g || !s) return null;
  const p = audio ? s.audio_playback : s.playback;
  const level = audio ? levels.music : levels.video;
  const silenced = audio && sceneMusic(s) === 0;
  return {
    id: audio ? "music" : "video", icon: audio ? "music" : "video", name: audio ? "Música" : "Vídeo",
    volume: p.volume, muted: p.muted, level: p.muted || silenced ? 0 : level,
    status: silenced && !p.muted ? no("wait", "Calada pela cena") : status({ routes: g.sound.routes[audio ? "music" : "video"], level, muted: p.muted }),
    set: (v) => {
      void live.send({ type: "media_volume", volume: v, audio });
      if (p.muted && v > 0) void live.send({ type: "media_mute", muted: false, audio });
    },
    mute: () => void live.send({ type: "media_mute", muted: !p.muted, audio }),
  };
}

/** Uma página ligada no navegador do Lumen: só toca no ar. */
function pageChannel(b: BrowserInfo): Channel {
  const g = live.general!;
  const muted = b.muted || g.sound.browser_muted;
  const level = b.air && !muted && b.state?.audible ? levels.browser : 0;
  return {
    id: `web:${b.id}`, icon: "globe", name: b.name, volume: b.volume, muted: b.muted, level,
    status: status({ routes: g.sound.routes.browser, level, muted, held: !b.air }),
    set: (v) => void api.browserAudio(b.id, { volume: v, muted: v > 0 ? false : undefined }).catch(fail),
    mute: () => void api.browserAudio(b.id, { muted: !b.muted }).catch(fail),
  };
}

/** Um programa do computador (Chrome, VLC…), com o som passando pelo Lumen. */
function programChannel(name: string): Channel {
  const g = live.general!;
  const p = programOf(g, name);
  const level = levels.computer.programs.find((x) => x.name === name)?.level ?? 0;
  const links = levels.computer.follows.filter((f) => f.program === name);
  // A igreja entra sozinha no som que segue uma janela capturada.
  const routes = links.length && p.routes.every((r) => r === TECH) ? [...p.routes, CHURCH] : p.routes;
  return {
    id: `pc:${name}`, icon: "monitor", name, volume: p.volume, muted: p.muted, level: p.muted ? 0 : level,
    status: status({ routes, level, muted: p.muted, held: links.length > 0 && !links.some((f) => f.on) }),
    set: (v) => void live.patchGeneral(withProgram(g, { ...p, volume: v })),
    mute: () => void live.patchGeneral(withProgram(g, { ...p, muted: !p.muted })),
  };
}

/** Os canais em uso: vídeo, música, as páginas ligadas, o quiz no ar e os programas abertos. */
export function channels(): Channel[] {
  const g = live.general;
  const s = live.state;
  if (!g || !s) return [];
  const list = [mediaChannel(false)!, mediaChannel(true)!];
  if (s.interactive.showing === "quiz") {
    list.push({
      id: "quiz", icon: "clock", name: "Quiz", volume: g.quiz_volume, muted: !g.quiz_sound, level: g.quiz_sound ? levels.quiz : 0,
      status: status({ routes: g.sound.routes.quiz, level: levels.quiz, muted: !g.quiz_sound }),
      set: (v) => void live.patchGeneral({ quiz_volume: v }),
      mute: () => void live.patchGeneral({ quiz_sound: !g.quiz_sound }),
    });
  }
  list.push(...(browsers.list?.sources ?? []).filter((b) => b.on).map(pageChannel));
  if (g.sound.computer) list.push(...levels.computer.programs.map((p) => programChannel(p.name)));
  return list;
}

export type SourceLevel = { name: string; level: number; status: Status };

/** O som de uma fonte de cena; `null`: fonte sem som (câmera, celular). */
export function sourceSound(id: string): SourceLevel | null {
  const g = live.general;
  if (!g) return null;
  const web = browserIdOf(id);
  if (web) {
    const b = browsers.list?.sources.find((x) => x.id === web);
    return b ? pageChannel(b) : null;
  }
  const kind = sourceKind(id);
  if (kind !== "window" && kind !== "screen") return null;
  const name = kind === "screen" ? "Tela" : "Janela";
  if (!g.sound.computer) return { name, level: 0, status: no("off", "Direto no computador") };
  const mine = sourceOf(g, id);
  if (mine.when === "never") return { name, level: 0, status: no("off", "Só a imagem") };
  const link = levels.computer.follows.find((f) => f.id === id);
  if (!link) return { name, level: 0, status: no("wait", kind === "screen" && !mine.program ? "Escolha o programa" : "Ainda não tocou") };
  const c = programChannel(link.program);
  return { name: link.program, level: c.level, status: link.on || c.muted ? c.status : no("wait", "Fora do ar") };
}
