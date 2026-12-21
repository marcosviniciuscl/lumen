// Tela pela rede: a interface aberta no navegador de uma TV, celular ou outro
// computador, servida pelo próprio Lumen (porta 7070). Fala com o computador
// do operador por WebSocket: recebe o estado ao vivo e as configurações e
// acerta o relógio para os vídeos ficarem sincronizados.
import type { GeneralSettings, LiveState, OutputConfig } from "./api";
import type { PerfSettings } from "./perf";
import { setClockOffset } from "./clock";

type Msg =
  | { type: "hello"; name: string }
  | { type: "state"; state: LiveState }
  | { type: "settings"; perf: PerfSettings | null; general: GeneralSettings; outputs: OutputConfig[] }
  | { type: "pong"; t: number; now_ms: number }
  | { type: "error"; message: string };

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
    const q = netScreenId ? `?screen=${encodeURIComponent(netScreenId)}` : "";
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
    ws.onmessage = (e) => this.onMessage(JSON.parse(e.data) as Msg);
    ws.onclose = () => {
      clearInterval(this.pingTimer);
      this.setOnline(false);
      // Wi-Fi caiu ou o Lumen fechou: continua tentando, cada vez mais devagar.
      setTimeout(() => this.connect(), this.retry);
      this.retry = Math.min(this.retry * 2, 5000);
    };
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
        throw new Error("Indisponível numa tela pela rede");
    }
  }
}

export const net = new Net();
