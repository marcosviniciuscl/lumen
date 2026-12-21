// Modo de depuração na interface (Configurações › Geral › Relatar um problema).
// Erros do JavaScript vão sempre para o lumen.log; com o modo ligado, também
// avisos, ações (teclas, MIDI, busca), navegação e comandos que falharam.
// Fora do programa instalado (demonstração), só aparecem no console.

let on = false;
let installed = false;
let sender: ((level: string, message: string) => Promise<unknown>) | null = null;
// No máximo 300 anotações a cada 10 s: um erro repetido não enche o disco.
let windowStart = 0;
let count = 0;

/** Qual janela anota: o operador ou um telão. */
function where() {
  const h = location.hash.replace(/^#\/?/, "");
  if (h.startsWith("output")) return h.replace("output", "telão").replace("/", " ") || "telão";
  if (location.pathname.startsWith("/overlay")) return "overlay";
  return "operador";
}

function fmt(v: unknown): string {
  if (v instanceof Error) return `${v.name}: ${v.message}${v.stack ? `\n${v.stack}` : ""}`;
  if (typeof v === "string") return v;
  try {
    return JSON.stringify(v);
  } catch {
    return String(v);
  }
}

function send(level: "error" | "warn" | "info" | "debug", message: string) {
  const now = Date.now();
  if (now - windowStart > 10_000) {
    windowStart = now;
    count = 0;
  }
  if (++count > 300) return;
  sender?.(level, `[${where()}] ${message}`).catch(() => {});
}

export function setDebug(v: boolean) {
  if (v !== on && sender) send("info", v ? "modo de depuração ligado na tela" : "modo de depuração desligado na tela");
  on = v;
}

export function debugOn() {
  return on;
}

/** Anota só com o modo de depuração ligado. A função evita montar o texto à toa. */
export function dlog(msg: string | (() => string)) {
  if (!on) return;
  send("debug", typeof msg === "function" ? msg() : msg);
}

/** Erros da tela: sempre anotados. */
export function elog(msg: string, err?: unknown) {
  send("error", err === undefined ? msg : `${msg}: ${fmt(err)}`);
}

/** Liga a captura de erros. `uiLog` manda ao programa (`ui_log`); sem ele, nada sai do console. */
export function installDebug(uiLog: ((level: string, message: string) => Promise<unknown>) | null) {
  if (installed) return;
  installed = true;
  sender = uiLog;
  window.addEventListener("error", (e) => {
    const at = e.filename ? ` em ${e.filename}:${e.lineno}:${e.colno}` : "";
    send("error", `erro: ${e.message}${at}${e.error?.stack ? `\n${e.error.stack}` : ""}`);
  });
  window.addEventListener("unhandledrejection", (e) => send("error", `promessa sem tratamento: ${fmt(e.reason)}`));
  const original = { error: console.error, warn: console.warn };
  console.error = (...a: unknown[]) => {
    original.error(...a);
    send("error", `console: ${a.map(fmt).join(" ")}`);
  };
  console.warn = (...a: unknown[]) => {
    original.warn(...a);
    if (on) send("warn", `console: ${a.map(fmt).join(" ")}`);
  };
}
