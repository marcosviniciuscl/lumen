// Tela pela rede: a interface aberta no navegador de uma TV, celular ou outro
// computador, servida pelo próprio Lumen (porta 7070). Fala com o computador
// do operador por WebSocket: recebe o estado ao vivo e as configurações e
// acerta o relógio para os vídeos ficarem sincronizados.
import type { GeneralSettings, LiveState, OutputConfig, Role } from "./api";
import type { PerfSettings } from "./perf";
import { setClockOffset } from "./clock";

type Msg =
  | { type: "hello"; name: string }
  | { type: "state"; state: LiveState }
  | { type: "settings"; perf: PerfSettings | null; general: GeneralSettings; outputs: OutputConfig[] }
  | { type: "pong"; t: number; now_ms: number }
  | { type: "auth"; required: boolean; paired: boolean; role?: Role }
  | { type: "paired"; token: string }
  | { type: "pair_failed"; message: string }
  | { type: "notice"; text: string }
  | { type: "reply"; id: number; result?: unknown; error?: string }
  | { type: "error"; message: string };

/** O controle pelo navegador (iPhone): http://<computador>:7070/controle. */
export const isRemotePage = typeof location !== "undefined" && location.pathname === "/controle";

/** O que este aparelho pode (o computador confere de novo a cada comando). */
export type Auth = { allowed: boolean; role: Role };
const TOKEN = "lumen-token";
/** Consultas que o servidor responde a aparelhos autorizados. */
const QUERIES = ["list_media", "bible_versions", "bible_lookup"];

/** Tela pedida no endereço (#/output/<id>); sem ela, a página de escolha. */
export const netScreenId: string | null =
  typeof location === "undefined" ? null : (location.hash.match(/^#\/output\/([^/?]+)/)?.[1] ?? null);

type Cb<T> = (v: T) => void;

class Net {
  state: LiveState | null = null;
  perf: PerfSettings | null = null;
  general: GeneralSettings | null = null;
  outputs: OutputConfig[] = [];
  name = "";
  online = false;
  auth: Auth | null = null;
  private seen = 0;
  private asked = 0;
  private waiting = new Map<number, { ok: (v: unknown) => void; fail: (e: Error) => void }>();
  private pairing: { ok: () => void; fail: (e: Error) => void } | null = null;
  private ws: WebSocket | null = null;
  private started = false;
  private retry = 500;
  private samples: { rtt: number; offset: number }[] = [];
  private pingTimer: ReturnType<typeof setInterval> | undefined;
  private ready!: Promise<void>;
  private resolveReady!: () => void;
  private l = {
    state: new Set<Cb<LiveState>>(),
    perf: new Set<Cb<PerfSettings>>(),
    general: new Set<Cb<GeneralSettings>>(),
    outputs: new Set<Cb<OutputConfig[]>>(),
    status: new Set<Cb<boolean>>(),
    error: new Set<Cb<string>>(),
    notice: new Set<Cb<string>>(),
    auth: new Set<Cb<Auth>>(),
  };

  constructor() {
    this.ready = new Promise((r) => (this.resolveReady = r));
  }

  start() {
    if (this.started) return;
    this.started = true;
    this.connect();
  }

  private connect() {
    const proto = location.protocol === "https:" ? "wss" : "ws";
    const token = isRemotePage ? this.token : "";
    const q = netScreenId ? `?screen=${encodeURIComponent(netScreenId)}` : token ? `?token=${encodeURIComponent(token)}` : "";
    const ws = new WebSocket(`${proto}://${location.host}/ws${q}`);
    this.ws = ws;
    ws.onopen = () => {
      this.retry = 500;
      this.setOnline(true);
      this.samples = [];
      // Algumas medidas rápidas no começo, depois uma a cada 10 s.
      let n = 0;
      clearInterval(this.pingTimer);
      this.pingTimer = setInterval(() => {
        this.ping();
        if (++n === 5) {
          clearInterval(this.pingTimer);
          this.pingTimer = setInterval(() => this.ping(), 10000);
        }
      }, 300);
    };
    ws.onmessage = (e) => {
      this.seen = Date.now();
      this.onMessage(JSON.parse(e.data) as Msg);
    };
    ws.onclose = () => {
      if (this.ws !== ws) return;
      const lost = new Error("Sem conexão com o Lumen");
      this.waiting.forEach((w) => w.fail(lost));
      this.waiting.clear();
      this.pairing?.fail(lost);
      this.pairing = null;
      clearInterval(this.pingTimer);
      this.setOnline(false);
      // Wi-Fi caiu ou o Lumen fechou: continua tentando, cada vez mais devagar.
      setTimeout(() => this.connect(), this.retry);
      this.retry = Math.min(this.retry * 2, 5000);
    };
  }

  /** Autorização deste aparelho, dada pelo computador. */
  get token() {
    return localStorage.getItem(TOKEN) ?? "";
  }

  /** A página voltou à tela: o iPhone derruba a conexão calado quando ela fica escondida. */
  wake() {
    const ws = this.ws;
    if (!ws || ws.readyState === WebSocket.CONNECTING) return;
    const asked = Date.now();
    this.ping();
    setTimeout(() => {
      if (this.ws !== ws || this.seen >= asked || ws.readyState === WebSocket.CLOSED) return;
      ws.onclose?.(new CloseEvent("close"));
      this.ws = null;
      ws.close();
    }, 1500);
  }

  /** Autoriza este aparelho com o código que aparece no computador. */
  pair(pin: string, name: string): Promise<void> {
    return new Promise((ok, fail) => {
      if (this.ws?.readyState !== WebSocket.OPEN) return fail(new Error("Sem conexão com o Lumen"));
      this.pairing = { ok, fail };
      this.ws.send(JSON.stringify({ type: "pair", pin, name }));
    });
  }

  private query(method: string, params: unknown): Promise<unknown> {
    return new Promise((ok, fail) => {
      if (this.ws?.readyState !== WebSocket.OPEN) return fail(new Error("Sem conexão com o Lumen"));
      const id = ++this.asked;
      this.waiting.set(id, { ok, fail });
      this.ws.send(JSON.stringify({ type: "request", id, method, params }));
    });
  }

  private ping() {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify({ type: "ping", t: performance.now() }));
  }

  private onMessage(m: Msg) {
    switch (m.type) {
      case "hello":
        this.name = m.name;
        break;
      case "state":
        this.state = m.state;
        this.l.state.forEach((cb) => cb(m.state));
        this.resolveReady();
        break;
      case "settings":
        this.perf = m.perf;
        this.general = m.general;
        this.outputs = m.outputs;
        if (m.perf) this.l.perf.forEach((cb) => cb(m.perf!));
        this.l.general.forEach((cb) => cb(m.general));
        this.l.outputs.forEach((cb) => cb(m.outputs));
        break;
      case "pong": {
        // Guarda a medida com a menor ida-e-volta (a mais confiável).
        const rtt = performance.now() - m.t;
        this.samples = [...this.samples, { rtt, offset: m.now_ms + rtt / 2 - Date.now() }].slice(-8);
        const best = this.samples.reduce((a, b) => (b.rtt < a.rtt ? b : a));
        setClockOffset(best.offset);
        break;
      }
      case "auth":
        this.auth = { allowed: m.paired || !m.required, role: m.role ?? "operator" };
        this.l.auth.forEach((cb) => cb(this.auth!));
        break;
      case "paired":
        localStorage.setItem(TOKEN, m.token);
        this.pairing?.ok();
        this.pairing = null;
        break;
      case "pair_failed":
        this.pairing?.fail(new Error(m.message));
        this.pairing = null;
        break;
      case "reply": {
        const w = this.waiting.get(m.id);
        this.waiting.delete(m.id);
        if (m.error) w?.fail(new Error(m.error));
        else w?.ok(m.result);
        break;
      }
      case "notice":
        this.l.notice.forEach((cb) => cb(m.text));
        break;
      case "error":
        this.l.error.forEach((cb) => cb(m.message));
        break;
    }
  }

  private setOnline(v: boolean) {
    this.online = v;
    this.l.status.forEach((cb) => cb(v));
  }

  on<K extends keyof Net["l"]>(kind: K, cb: Net["l"][K] extends Set<infer C> ? C : never) {
    this.start();
    (this.l[kind] as Set<unknown>).add(cb);
  }

  /** Os comandos que uma tela pela rede usa. */
  async invoke(cmd: string, args?: Record<string, unknown>): Promise<unknown> {
    this.start();
    switch (cmd) {
      case "get_state":
        await this.ready;
        return this.state;
      case "get_perf":
        await this.ready;
        return this.perf;
      case "get_general":
        await this.ready;
        return this.general;
      case "get_outputs":
        await this.ready;
        return this.outputs;
      case "apply":
        if (this.ws?.readyState !== WebSocket.OPEN) throw new Error("Sem conexão com o Lumen");
        this.ws.send(JSON.stringify(args?.cmd));
        return;
      case "open_screens":
      case "monitors":
        return [];
      case "close_screen":
        return;
      default:
        if (isRemotePage && QUERIES.includes(cmd)) return this.query(cmd, args ?? {});
        throw new Error("Indisponível numa tela pela rede");
    }
  }
}

export const net = new Net();
