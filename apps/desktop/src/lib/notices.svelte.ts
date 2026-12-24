// Central de notificações (o sino do cabeçalho): o que o Rust guarda
// (src-tauri/src/notices.rs: celulares, telas, transmissão, recados do
// launcher) e os erros que a interface mostrou. Na demonstração, só na memória.
import { api, inTauri, onNotice, type Notice, type NoticeLevel } from "./api";
import { live } from "./live.svelte";

class Notices {
  list = $state<Notice[]>([]);
  unread = $derived(this.list.filter((n) => !n.read).length);
  private started = false;
  private localId = 1_000_000_000;

  async init() {
    if (this.started) return;
    this.started = true;
    await onNotice((n, toast) => {
      this.upsert(n);
      if (toast) live.toast(n.title, n.level === "error" || n.level === "warn");
    });
    const saved = await api.listNotices().catch(() => [] as Notice[]);
    // O que chegou pelo evento enquanto lia continua.
    const ids = new Set(this.list.map((n) => n.id));
    this.list = [...saved.filter((n) => !ids.has(n.id)), ...this.list].sort(
      (a, b) => a.id - b.id,
    );
  }

  private upsert(n: Notice) {
    const i = this.list.findIndex((x) => x.id === n.id);
    if (i >= 0) this.list[i] = n;
    else this.list.push(n);
  }

  /** Guarda algo que a interface já mostrou (um erro no balão). */
  record(level: NoticeLevel, kind: string, title: string, body = "") {
    if (inTauri) {
      void api.addNotice(level, kind, title, body).catch(() => {});
      return;
    }
    const last = this.list[this.list.length - 1];
    const now = Date.now();
    if (
      last &&
      last.title === title &&
      last.body === body &&
      now - last.at_ms < 60_000
    ) {
      last.count++;
      last.at_ms = now;
      last.read = false;
      return;
    }
    this.list.push({
      id: this.localId++,
      at_ms: now,
      level,
      kind,
      title,
      body,
      read: false,
      count: 1,
    });
  }

  markRead() {
    if (!this.unread) return;
    for (const n of this.list) n.read = true;
    void api.readNotices().catch(() => {});
  }

  clear() {
    this.list = [];
    void api.clearNotices().catch(() => {});
  }
}

export const notices = new Notices();
