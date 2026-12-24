// Atalhos de teclado e controle MIDI (Configurações › Atalhos e MIDI).
// As teclas ficam em `general.controls.keys` (ação → teclas separadas por
// vírgula); ação sem nada lá usa a tecla padrão.
import { inTauri, onMidi, api, type Controls } from "./api";
import { dlog } from "./debug";
import { live } from "./live.svelte";

export type ActionId =
  | "next"
  | "prev"
  | "go_live"
  | "play_pause"
  | "clear"
  | "background"
  | "logo"
  | "black"
  | "clear_live"
  | "hide_alert"
  | "search"
  | "bible";

export const ACTIONS: { id: ActionId; label: string; keys: string }[] = [
  { id: "next", label: "Próximo slide", keys: "ArrowRight,ArrowDown,PageDown" },
  { id: "prev", label: "Slide anterior", keys: "ArrowLeft,ArrowUp,PageUp" },
  { id: "go_live", label: "Mandar a prévia para o ar", keys: "Enter" },
  { id: "play_pause", label: "Tocar / pausar vídeo ou música", keys: "Space" },
  { id: "clear", label: "Limpar (só o texto some)", keys: "F1" },
  { id: "background", label: "Só o papel de parede", keys: "F2" },
  { id: "logo", label: "Logo", keys: "F3" },
  { id: "black", label: "Tela preta", keys: "F4" },
  { id: "clear_live", label: "Tirar tudo do ar", keys: "" },
  { id: "hide_alert", label: "Esconder o aviso", keys: "" },
  { id: "search", label: "Buscar (Bíblia, músicas, mídia, ações…)", keys: "Ctrl+KeyK" },
  { id: "bible", label: "Abrir a Bíblia", keys: "Ctrl+KeyB" },
];

const MODS = ["Control", "Shift", "Alt", "Meta"];

/** Tecla com modificadores, independente do idioma do teclado: "Ctrl+KeyK". */
export function comboOf(e: KeyboardEvent): string {
  if (MODS.includes(e.key)) return "";
  const parts = [];
  if (e.ctrlKey || e.metaKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  parts.push(e.code || codeOf(e.key));
  return parts.join("+");
}

/** Sem `code` (teclados virtuais, automação), monta o mesmo nome a partir da tecla. */
function codeOf(key: string): string {
  if (/^[a-z]$/i.test(key)) return `Key${key.toUpperCase()}`;
  if (/^[0-9]$/.test(key)) return `Digit${key}`;
  return key === " " ? "Space" : key;
}

const NAMES: Record<string, string> = {
  ArrowRight: "→", ArrowLeft: "←", ArrowUp: "↑", ArrowDown: "↓", Space: "Espaço", Enter: "Enter",
  PageDown: "Page Down", PageUp: "Page Up", Escape: "Esc", Backspace: "Apagar", Delete: "Del", Tab: "Tab",
  NumpadEnter: "Enter (numérico)", Period: ".", Comma: ",", Slash: "/", Minus: "-", Equal: "=",
};

export function keyLabel(combo: string): string {
  return combo
    .split("+")
    .map((p) => NAMES[p] ?? p.replace(/^Key/, "").replace(/^Digit/, "").replace(/^Numpad/, "Num "))
    .join(" + ");
}

export function keysFor(id: ActionId, c: Controls | undefined): string[] {
  const own = c?.keys[id];
  const raw = own !== undefined ? own : (ACTIONS.find((a) => a.id === id)?.keys ?? "");
  return raw.split(",").filter(Boolean);
}

export function actionForKey(combo: string, c: Controls | undefined): ActionId | null {
  return ACTIONS.find((a) => keysFor(a.id, c).includes(combo))?.id ?? null;
}

/** Telas que usam as próprias teclas (ex.: as setas movem a camada no editor
 * de cena): enquanto uma delas disser que a tecla é dela, o atalho não roda. */
const keyOwners = new Set<(e: KeyboardEvent) => boolean>();
export function ownKeys(f: (e: KeyboardEvent) => boolean) {
  keyOwners.add(f);
  return () => void keyOwners.delete(f);
}
export const keyIsOwned = (e: KeyboardEvent) => [...keyOwners].some((f) => f(e));

/** Funciona mesmo digitando num campo (F1–F4, Ctrl+…). */
export function worksWhileTyping(combo: string) {
  return /^(Ctrl|Alt)\+/.test(combo) || /^F\d+$/.test(combo);
}

// ---------- Quem executa as ações (a janela do operador) ----------

let handler: ((id: ActionId) => void) | null = null;
export function setActionHandler(h: (id: ActionId) => void) {
  handler = h;
}
export function runAction(id: ActionId) {
  handler?.(id);
}

// ---------- MIDI ----------

/** Decodifica mensagens MIDI (o mesmo do Rust em midi.rs). */
export function midiMessage(data: ArrayLike<number>, last: Map<string, number>): string | null {
  const [st, d1 = 0, d2 = 0] = Array.from(data);
  if (st === undefined || st < 0x80 || st >= 0xf0) return null;
  const kind = st & 0xf0;
  const ch = (st & 0x0f) + 1;
  if (kind === 0x90 && d2 > 0) return `note:${ch}:${d1}`;
  if (kind === 0xc0) return `pc:${ch}:${d1}`;
  if (kind === 0xb0) {
    const k = `${ch}:${d1}`;
    const before = last.get(k) ?? 0;
    last.set(k, d2);
    return d2 >= 64 && before < 64 ? `cc:${ch}:${d1}` : null;
  }
  return null;
}

export function midiLabel(m: string): string {
  const [k, ch, n] = m.split(":");
  const what = k === "note" ? `Nota ${n}` : k === "cc" ? `Controle ${n}` : `Programa ${n}`;
  return `${what} · canal ${ch}`;
}

class Midi {
  /** Aparelhos MIDI ligados. */
  devices = $state<string[]>([]);
  /** Esperando uma mensagem para ligar a esta ação. */
  learning = $state<ActionId | null>(null);
  /** Última mensagem recebida (para o operador ver que chega). */
  lastMessage = $state<{ device: string; message: string } | null>(null);
  available = $state(false);
  private started = false;

  async start() {
    if (this.started) return;
    this.started = true;
    if (inTauri && navigator.userAgent.includes("Linux")) {
      // Linux: o próprio programa lê os aparelhos (a WebView não tem Web MIDI).
      this.available = true;
      await onMidi((m) => this.receive(m.device, m.message));
      const refresh = () => api.midiDevices().then((l) => (this.devices = l.map((d) => d.name))).catch(() => {});
      refresh();
      setInterval(refresh, 5000);
      return;
    }
    const nav = navigator as Navigator & { requestMIDIAccess?: () => Promise<MIDIAccess> };
    if (!nav.requestMIDIAccess) return;
    try {
      const access = await nav.requestMIDIAccess();
      this.available = true;
      const last = new Map<string, number>();
      const hook = () => {
        this.devices = [];
        access.inputs.forEach((input) => {
          this.devices.push(input.name ?? "MIDI");
          input.onmidimessage = (e) => {
            const msg = e.data && midiMessage(e.data, last);
            if (msg) this.receive(input.name ?? "MIDI", msg);
          };
        });
      };
      hook();
      access.onstatechange = hook;
    } catch {
      this.available = false;
    }
  }

  private receive(device: string, message: string) {
    this.lastMessage = { device, message };
    const g = live.general;
    if (!g) return;
    const chosen = g.controls.midi_device;
    if (chosen && chosen !== device) return;
    if (this.learning) {
      const action = this.learning;
      this.learning = null;
      const midi = g.controls.midi.filter((b) => b.message !== message && b.action !== action);
      midi.push({ message, action });
      void live.patchGeneral({ controls: { ...g.controls, midi } });
      return;
    }
    const b = g.controls.midi.find((x) => x.message === message);
    dlog(`MIDI ${device} ${message} → ${b?.action ?? "sem ação"}`);
    if (b) runAction(b.action as ActionId);
  }
}

export const midi = new Midi();
