// Controle do OBS pelo obs-websocket 5 (já vem no OBS 28+): troca cenas
// sozinho conforme o que é projetado e liga/desliga transmissão e gravação.
import type { LiveState } from "./api";

export type ObsTrigger = "video" | "bible" | "song" | "black";
export const obsTriggerLabel: Record<ObsTrigger, string> = {
  video: "Ao projetar vídeo",
  bible: "Ao projetar Bíblia",
  song: "Ao iniciar música",
  black: "Tela preta (F4)",
};
type Auto = { scene: string; on: boolean };
type Saved = { url: string; password: string; auto: Partial<Record<ObsTrigger, Auto>>; connect: boolean };

const KEY = "lumen-obs";

async function sha256b64(text: string) {
  const buf = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return btoa(String.fromCharCode(...new Uint8Array(buf)));
}

class Obs {
  url = $state("ws://127.0.0.1:4455");
  password = $state("");
  auto = $state<Partial<Record<ObsTrigger, Auto>>>({});
  status = $state<"off" | "connecting" | "on" | "error">("off");
  error = $state<string | null>(null);
  scenes = $state<string[]>([]);
  current = $state<string | null>(null);
  streaming = $state(false);
  recording = $state(false);
  /** Quando começou a transmissão (para o "ao vivo 1:12:08"). */
  streamSince = $state<number | null>(null);

  private ws: WebSocket | null = null;
  private seq = 0;
  private pending = new Map<string, (d: any) => void>();
  private retry: ReturnType<typeof setTimeout> | undefined;
  private wanted = false;

  constructor() {
    try {
      const s: Saved = JSON.parse(localStorage.getItem(KEY) ?? "null");
      if (s) {
        this.url = s.url;
        this.password = s.password;
        this.auto = s.auto ?? {};
        this.wanted = s.connect;
      }
    } catch {}
  }

  private save() {
    localStorage.setItem(KEY, JSON.stringify({ url: this.url, password: this.password, auto: this.auto, connect: this.wanted }));
  }

  /** Reconecta sozinho ao abrir o programa, se estava ligado. */
  start() {
    if (this.wanted && this.status === "off") this.connect();
  }

  setAuto(t: ObsTrigger, a: Auto) {
    this.auto = { ...this.auto, [t]: a };
    this.save();
  }

  connect() {
    this.wanted = true;
    this.save();
    this.open();
  }

  disconnect() {
    this.wanted = false;
    this.save();
    clearTimeout(this.retry);
    this.ws?.close();
    this.ws = null;
    this.status = "off";
  }

  private open() {
    clearTimeout(this.retry);
    this.ws?.close();
    this.status = "connecting";
    this.error = null;
    let ws: WebSocket;
    try {
      ws = new WebSocket(this.url.trim());
    } catch (e) {
      this.fail(String(e));
      return;
    }
    this.ws = ws;
    ws.onmessage = (e) => this.onMessage(JSON.parse(e.data));
    ws.onclose = (e) => {
      if (this.ws !== ws) return;
      this.ws = null;
      if (e.code === 4009) this.fail("Senha do OBS errada.");
      else if (this.status === "on" || this.status === "connecting") this.fail("OBS não respondeu. Ele está aberto com o WebSocket ligado?");
      if (this.wanted && e.code !== 4009) this.retry = setTimeout(() => this.open(), 5000);
    };
  }

  private fail(msg: string) {
    this.status = "error";
    this.error = msg;
  }

  private send(op: number, d: object) {
    this.ws?.send(JSON.stringify({ op, d }));
  }

  request<T = any>(requestType: string, requestData?: object): Promise<T> {
    const requestId = String(++this.seq);
    return new Promise((ok, bad) => {
      if (!this.ws || this.status !== "on") return bad(new Error("OBS desconectado"));
      this.pending.set(requestId, (d) => (d.requestStatus?.result ? ok(d.responseData) : bad(new Error(d.requestStatus?.comment ?? "OBS recusou"))));
      this.send(6, { requestType, requestId, requestData });
    });
  }

  private async onMessage(m: { op: number; d: any }) {
    if (m.op === 0) {
      // Hello: autentica se o OBS pedir senha.
      const a = m.d.authentication;
      const authentication = a ? await sha256b64((await sha256b64(this.password + a.salt)) + a.challenge) : undefined;
      // Assina eventos gerais, de cenas e de saídas.
      this.send(1, { rpcVersion: 1, authentication, eventSubscriptions: 1 | 4 | 64 });
    } else if (m.op === 2) {
      this.status = "on";
      this.refresh();
    } else if (m.op === 7) {
      this.pending.get(m.d.requestId)?.(m.d);
      this.pending.delete(m.d.requestId);
    } else if (m.op === 5) {
      const { eventType: t, eventData: d } = m.d;
      if (t === "CurrentProgramSceneChanged") this.current = d.sceneName;
      else if (t === "SceneListChanged") this.refresh();
      else if (t === "StreamStateChanged") {
        this.streaming = d.outputActive;
        this.streamSince = d.outputActive ? (this.streamSince ?? Date.now()) : null;
      } else if (t === "RecordStateChanged") this.recording = d.outputActive;
    }
  }

  async refresh() {
    try {
      const l = await this.request<{ scenes: { sceneName: string }[]; currentProgramSceneName: string }>("GetSceneList");
      this.scenes = l.scenes.map((s) => s.sceneName).reverse();
      this.current = l.currentProgramSceneName;
      const st = await this.request<{ outputActive: boolean; outputDuration: number }>("GetStreamStatus");
      this.streaming = st.outputActive;
      this.streamSince = st.outputActive ? Date.now() - st.outputDuration : null;
      this.recording = (await this.request<{ outputActive: boolean }>("GetRecordStatus")).outputActive;
    } catch {}
  }

  setScene(name: string) {
    return this.request("SetCurrentProgramScene", { sceneName: name });
  }
  toggleStream() {
    return this.request("ToggleStream");
  }
  toggleRecord() {
    return this.request("ToggleRecord");
  }

  /** Troca a cena do OBS conforme o que acabou de ir ao ar. */
  onState(before: LiveState | null, s: LiveState) {
    if (this.status !== "on" || !before) return;
    let t: ObsTrigger | null = null;
    if (s.mode === "black" && before.mode !== "black") t = "black";
    else {
      const now = s.live?.item ?? s.live_media_item;
      const was = before.live?.item ?? before.live_media_item;
      if (now && now !== was) {
        const k = s.service.items.find((i) => i.id === now)?.kind;
        t = k === "video" ? "video" : k === "bible" ? "bible" : k === "song" ? "song" : null;
      }
    }
    const a = t && this.auto[t];
    if (a?.on && a.scene && a.scene !== this.current) this.setScene(a.scene).catch(() => {});
  }
}

export const obs = new Obs();
